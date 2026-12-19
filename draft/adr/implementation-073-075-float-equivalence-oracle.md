# Implementation design: the float equivalence oracle (ADR-073/074/075)

Implementation design for task 018, increment 1: an independent bit-exact
evaluator that checks semantic equivalence between the published float
bodies and the canonical AST on existing programs. Status: implemented and
executed locally; awaiting Required CI. Increment 2 (the Z3 and native
channels below) is implemented and executed locally against Z3 4.8.12 on
Linux x86-64; its tests stay `#[ignore = "requires Z3"]` and outside
Required CI by the owner decision of 2026-12-12. Increment 3 (the
package-wide state machine below) is implemented and executed locally;
awaiting Required CI.

This document is an implementation record, not an accepted architecture
decision: it does not change any accepted ADR and introduces no production
profile.

## Problem and objective

Task 018 requires checking semantic equivalence between the old frontend
representation and the new canonical AST on existing programs. The float
fragment needs this check independently of the code that defines the
semantics: an evaluator that shares arithmetic with the admission library
(`float_literal`, `float_conversion`) would confirm its own assumptions.
The oracle below re-derives every float semantics decision from the
documentation (lang.md, ADR-043, ADR-047) and compares observations across
independent channels, so an admission bug and an oracle bug diverge instead
of cancelling.

Objective: one committed test suite in the server crate that (a) evaluates
canonical float bodies with the oracle, (b) compares the results against
exact rational expectations, hosted runtime types, hand-written references
and a mechanically re-derived published-row inventory, and (c) fails closed
on any divergence or on any published row that loses its explicit
equivalence status.

## Channels

| Channel | Meaning | Source of truth | Increment |
| --- | --- | --- | --- |
| O | The independent oracle over the canonical AST | `draft/src/server/float_oracle.rs` | 1 (this increment) |
| P | Published exact-rational vectors | `float_equivalence_vectors.py` → `fixtures/float_equivalence_core.json` | 1 |
| RT | Hosted runtime types | std `f32`/`f64`, the software small-float types, the x87 `F80` pair | 1 |
| R | Hand-written Rust references of the control-flow fixtures | the test module | 1 |
| Z | The Z3 proof path over the same bodies | `floating_body`/`floating_terms`, concretized under exact input fixations | 2 (implemented; outside Required CI) |
| N | The native package execution path | `native` runtime on target, through a linked rustc harness | 2 (implemented; outside Required CI) |

The comparisons are `O = P` (1091 vectors), `O = RT` (937 of them; 154
skipped with recorded reasons), `O = R` (control-flow fixtures) and the
inventory re-derivation of all 113 published float rows.

## Architecture

```mermaid
flowchart LR
    SRC["Sources and published bodies<br/>(libm canonicalBody, fixture sources)"]
    subgraph readers["Three reader channels"]
        RD1["Canonical projection reader<br/>syn -> float proof IR -> project_float_ir"]
        RD2["Authored surface<br/>AuthoredStatement -> ScalarBody::normalize"]
        RD3["Published SPG rows<br/>functions.json + function_signatures.json"]
    end
    subgraph bodies["Canonical AST bodies"]
        B1["Control-flow bodies<br/>(guard, tail if, join, let-else,<br/>discard-try, guarded match, while, for, loop)"]
        B2["Primitive bodies<br/>(arith, neg, compare, cast, bits,<br/>F80 words, word/bit ops, primitive calls)"]
        B3["Published row bodies"]
    end
    ORC["Oracle O<br/>independent rational RNE evaluator"]
    VEC["Vectors P<br/>Python Fraction RNE fixture"]
    RT["Runtime types RT<br/>f32/f64, small-float, x87 F80"]
    REF["References R<br/>hand-written Rust"]
    INV["Inventory re-derivation<br/>113 implHash-pinned rows"]
    Z3["Z3 model concretization Z<br/>exact input fixations, get-value outputs"]
    NAT["Native execution N<br/>build_package + linked rustc harness"]
    CMP["Observation comparison<br/>exact bits / NaN class / signed zero / trace"]
    SRC --> RD1 --> B1
    SRC --> RD2 --> B2
    SRC --> RD3 --> B3
    B1 --> ORC
    B2 --> ORC
    B3 --> INV
    ORC --> CMP
    VEC --> CMP
    RT --> CMP
    REF --> CMP
    INV --> CMP
    B1 -.-> Z3
    B2 -.-> Z3
    Z3 --> CMP
    B2 -.-> NAT
    NAT --> CMP
```

Figure: every body reaches the comparison through one of the three reader
channels; the four evidence channels (O, P, RT, R) plus the inventory
re-derivation feed the same observation comparison. All five are
independent: no channel imports arithmetic from another. The dashed edges
are the increment-2 channels: Z concretizes the proof model over the same
bodies under exact input fixations, and N executes authored packages
through the native runtime and a linked rustc harness.

### The oracle module

`draft/src/server/float_oracle.rs` is `#[cfg(test)]` inside the server
crate and never compiles into production. Its parts:

1. **Typed domain** — `Value`: `Bool`, fixed-width integers (`I8..U64`,
   `Usize`, exact and range-checked), the word-only `U128`, floats as
   `(format, canonical bits, NaN payload observability)`, tagged
   `Option`/`Result` sums, arrays and allocation owners.
2. **Rational engine** — an exact `Rational` on `num-bigint` with an
   independent round-to-nearest-even implementation (~70 lines): floor
   log2 by bit length with a bounded correction, gradual underflow on the
   clamped exponent, ties-to-even on the scaled remainder, the F8E4M3FN
   reserved-slot rule (exactly 464 rounds to 448; larger magnitudes become
   the canonical NaN) and the F80 word-pair encoding with the explicit
   integer bit. No `float_literal` or `float_conversion` code participates.
3. **Node evaluation** — literals, arithmetic with one nearest-even
   rounding step per operation, negation (sign-bit flip preserving NaN
   payloads), IEEE comparisons (signed zeros equal, NaN unordered),
   `float_cast` (one rounding step in the destination; overflow to signed
   infinity; an F80 cast past the finite range fails closed as outside
   defined semantics), `float_to_bits`/`float_from_bits`,
   `f80_from_words`/`f80_sign_exponent`/`f80_significand` with the
   integer-bit rule (a mismatched integer bit yields the positive
   canonical quiet NaN), `word_cast` (equal widths keep bits, narrowing
   keeps low bits, widening extends by source signedness, a width change
   with mismatched signedness fails closed), `u128` bit operations,
   `f80_from_integer` (exact widening) and `f80_to_integer` in Proof
   (fits precondition re-checked fail closed) and Checked (the minimal
   integer-option form) modes, integer conversions in Proof mode, the sum
   constructors, `CheckedArithmetic` (overflow and division by zero become
   scalar failures), `Compare`, `If`/`Match`/`Try`/temp-join normalized
   forms, the counted `while` under the unroll budget, `Assign` over local
   and element places, `slice_len`/`index`/array literals/range views, the
   `for` traversal (the iterator evaluates exactly once; owned owners
   drain), the unconditional `loop` with a break-limit budget, `discard`
   (exits propagate), and `Fail` as a scalar failure outcome.
4. **Coverage trace** — taken then/else branch counts, structural and
   taken match-arm counts, temporary-join detection (branches ending with
   one shared `temp_let`) with a structural bound check (the join
   identifier must be bound after the owning statement completes), and the
   global loop-iteration budget (4096).

### The observation criterion

Per lang.md, F32/F64 NaN payloads are implementation-defined, so a
*computed* NaN in those formats carries only its quiet-NaN class; the
oracle tracks the provenance (`nan_payload_unobserved`, set only for
computed F32/F64 NaN) and a bit observation of such a payload fails closed
instead of lying. *Through-bits* NaNs — literals, `from_bits`, negation —
keep exact payload bits. F16, both FP8 formats and F80 pin the positive
canonical quiet NaN for every computed NaN, so their observations stay
exact. Signed zeros keep their sign through every operation, with the
IEEE zero-sum rules (`+0 + -0 = +0`, `-0 + -0 = -0`, `x - x = +0`,
products and quotients take the operand sign XOR). The control-flow trace
is the coverage counters above; the fixtures assert both if branches ran,
every authored match arm ran (nested guard fallthrough matches repeat arms
verbatim, so structural entries stay above the authored arm count while
the per-arm outcomes prove each authored arm's semantics), every
temporary join bound and the loops iterated.

```mermaid
flowchart TD
    Q["Result of one operation"] --> C{"Class?"}
    C -->|finite| E["Exact bits<br/>(single nearest-even rounding step)"]
    C -->|signed zero| Z["Exact signed zero bits"]
    C -->|overflow| F{"Format rule"}
    F -->|F16/F8E5M2/F32/F64/F80| I["Signed infinity bits"]
    F -->|F8E4M3FN| N["Canonical NaN 0x7f"]
    C -->|"NaN input or invalid op"| P{"Format?"}
    P -->|F16/F8E4M3FN/F8E5M2/F80| CN["Canonical quiet NaN, exact"]
    P -->|F32/F64| QC["Quiet-NaN class only<br/>payload unobserved"]
```

Figure: the fail-closed-free observation paths. Only the computed F32/F64
NaN loses its payload; every other path commits exact bits.

### The vector fixture

`draft/build/server/tests/float_equivalence_vectors.py` computes every
expectation with `fractions.Fraction` and its own nearest-even engine
(zero shared code with Rust). The committed
`fixtures/float_equivalence_core.json` holds 1091 vectors: signed zeros,
subnormals and their boundaries, one-ulp neighbors, powers of two, exact
rounding midpoints (including the F16 65520, F8E5M2 61440 and
F8E4M3FN 448/464 overflow ties and the tie-to-underflow and tie-to-zero
divisions), signed infinities, canonical and payload NaNs, F80 canonical
word pairs with integer-bit mismatches, integer widening and the checked
and proof integer conversions, word casts, shifts and bit operations.
The header records the generator, the UTC timestamp, the source revision
and the semantics summary; the generator is reproducible with one command.

### The runtime channel

The runtime channel `include!`s `native_small_float.rs` (the software
`F16`/`F8E4M3FN`/`F8E5M2` types) and, on `x86-64`, `native_f80.rs` (the
x87 word-pair type), exactly like the native translation unit includes
them and like `native_local_tasks` includes its probe module. Comparisons
follow the observation criterion: computed F32/F64 NaN results check
NaN-ness only; everything else compares exact bits. 937 vectors run;
154 stay honestly outside: 40 F80 narrowing casts and 114 word, integer
and sum-channel vectors have no runtime form in this channel.

### The control-flow fixtures

Six source fixtures lower through the canonical projection reader (guard,
tail if, temporary join, let-else, discard-try, guarded match) and five
bodies are authored over the canonical surface (counted while with the
derived measure, array literal with range view, traversal, length and
index, the unconditional loop with break over an allocation owner with
push/len/capacity, and the two published bodies below). Every result
agrees with a hand-written Rust reference. The published
`checked_u64_source` and `try_to_i32_f80` bodies are authored over the
canonical word nodes (word shifts, bit operations, dynamic shifts, proof
integer conversions) because the float proof-IR reader currently rejects
their ordered word comparisons — a reader-fragment gap, not an AST gap,
recorded under unresolved questions.

### The published-row inventory

`published_float_rows_have_explicit_equivalence_status` resolves the
113 selected libm functions by their immutable implementation hashes. The
historical lowering and the canonical projection use the same schema,
edition and resolved call catalog. Compare both BodyHash values on each
row. The separate runtime tests still exercise the reachable callees on
concrete vectors. A zero input can lie outside the function's domain.
It has no role in this classification.

### The package-wide state machine (implemented)

The [snapshot](../build/server/tests/fixtures/package_equivalence_snapshot.json)
records every shipped implementation exactly once. The server tests
regenerate the classifications in memory and compare row identity, package,
status, reason and the matched `body_hash`. Only an `EQUIVALENT` row
carries that field. Both projections must reproduce the pinned digest, so
a change that moves both hashes together still requires review. The inventory
checker requires a 64-digit lowercase hexadecimal digest for every equivalent
body and rejects matched hashes on declarations and coverage gaps. A provider
with an unchanged pinned reference can be checked independently of its callers.
Every uncovered provider remains visible as a separate gap.

| Classification | Evidence | Effect on completeness |
| --- | --- | --- |
| `EQUIVALENT` | Both paths produce the same validated BodyHash in one schema and edition | That body passes |
| `NOT_REPRESENTABLE` | A projection is missing or cannot produce a validated hash | Blocks adoption |
| `UNSUPPORTED_BY_OLD_FRONTEND` | No historical lowering exists for the selected body | Blocks adoption pending independent evidence |
| `DECLARATION` | The row is a foreign declaration without executable code | Its ABI and linkage checks remain separate |

Two valid but unequal hashes fail the classifier immediately. They have
no inventory status. Even deliberate snapshot regeneration must stop
before writing any classifications if the two projections disagree.

For registered builtin wrappers, the historical path reconstructs the
node from the operation, immutable contract and declared parameters. The
authoring path parses the tail expression and checks argument order. Both
paths validate and hash the resulting envelopes. Native operations with
source bodies still require this comparison, even if an example compiled
and ran successfully.

For the [published SIMD leaf functions](../src/server/simd_projection.rs),
select each published Linux x86-64 binding by its exact libm interface.
Recompute the original implementation identity and require a leaf with
the expected prototype. The historical witness checks the emitted Rust
function, including lane type, operand order, instruction template
and result conversion. A splat retains the scalar and exact lane count. The candidate reads the stored body
through the callable frontend. For additions, both trees preserve the
register operation and its operand slots. Replacing a wrapping add with a saturating add
changes the hash even when the argument types coincide. The three loads
preserve the shared fixed-size array borrow. The three standalone stores
preserve the exclusive destination and vector parameter order. Their
historical witness checks the complete emitted function, including the
mutable borrow, whole-array write and Unit result. The canonical path
uses the same typed store projection as unified authoring.

The [archived SIMD byte shuffle](../src/server/simd_dispatch_comparison.rs)
checks the full dispatch and original U8 block provider bindings.
The historical emission and canonical comparison retain the SSSE3
guard, the two register operands and the scalar fallback. Its
counted loop reads a selector before overwriting that lane. The
selector's high bit selects zero and the low four bits select the
input lane otherwise. The native witness checks all selector
values at every lane position at O0 and O3 against a fixed
independent input pattern, including a test-only copy of the
dispatcher that enters the fallback.

The matching [archived I32 multiply](../src/server/simd_dispatch_comparison.rs)
checks the SSE4.1 guard, packed instruction, original register
operands, and the exact I32 block load and store requirements.
The scalar fallback sign-extends each pair of I32 lanes to I64,
multiplies at that width, then retains the low 32 bits and
restores the original lane order. The products fit in signed
I64 for every signed I32 operand pair. The comparison reader
uses the existing same-signed word casts for both directions.
Native tests exercise boundary products in the original dispatch
and forced fallback.

The [archived horizontal binary64 sum](../src/server/simd_horizontal_comparison.rs)
checks the SSE3 `haddpd` branch and the SSE2 pair of unpack
instructions followed by `addpd`. Both emitted arithmetic
operations must set MXCSR to `0x1f80` and restore its saved value.
The independent canonical tree preserves both operand positions,
the high-word walk that distinguishes infinities from NaNs, and
the two writes that replace each NaN with the positive canonical
quiet NaN. The x86-64 witness compares result bits and restoration
of a nondefault caller MXCSR in both branches at O0 and O3. Other
dispatch bodies require their own comparisons.

For [five stdlib operations](../src/server/stdlib_projection.rs),
match the complete lowered functions to independent typed trees.
The [shared harness](../src/server/native_projection.rs) checks the
original package and its selected dependencies, binding, target and
absence of outgoing package calls. Compare `is_empty`, `first_byte`,
`append_byte`, `append_bytes` and `write_decimal_digits` with their
callable projections. Check the length intrinsic, allocation helpers
and exact record revision where the operation uses them.

For the [linux_net size query](../src/server/layout_projection.rs),
follow the published structure binding to the selected type. Check
the historical proof premise against its C layout and retain that
type hash in the reference body. A different type with the same size
cannot satisfy the comparison. The callable and layout checks measure
projection agreement only. Execution and proof remain separate.

The [archived bootstrap frame layout](../src/server/bootstrap_layout_comparison.rs)
compares the complete emitted scan and its original checked stride
and signed byte reader calls. It accepts counts from 1 through 256
and checks the exact end at four prefix bytes plus five bytes per slot.
The checked stride error returns zero before reading that slot.
The independently encoded BodyHash retains the original pins.
The active named layout reader still requires the unified pins.
Native witnesses check the short, exact and long lengths for every
supported count and exercise out-of-range counts.

The [archived guard-projector comparison](../src/server/bootstrap_projector_equivalence.rs)
matches the published eight-field dispatcher and the source rewriter
after recovering the original spellings of their native call and
slice adapters. It compares the complete source shapes, including
the dispatcher field order, mode-three platform checks, the two
rewrite windows and the original package requirements. The dispatcher
has an independently encoded BodyHash under the archived provider
pins. Native archive and conformance artifacts are compared against
the independent byte oracle in the guard-projector integration test.

The [archived command-projector comparison](../src/server/bootstrap_projector_equivalence.rs)
covers the combined and full dispatchers and their multi and leaf
rewriters. The comparison rechecks the incoming and outgoing obligations
on each function and recovers the original pins from emitted calls.
The canonical bodies keep the original ordered routes, frame and
platform checks, rewrite tables, cursor limits and quote handling.
The [native byte oracle](../build/server/tests/unified_first_block_e2e.py)
checks both dispatch routes against independent expected outputs and
refusals using the archive and the conformance artifacts.

The [archived read emitter](../src/server/bootstrap_projector_equivalence.rs)
matches the original scanner and decimal parser calls, including the
exclusive result slice, and both vector requirements. The typed
comparison retains all 41 grammar tokens and the original `b"Usize"`
bytes. The independent LSR byte oracle checks the matching fallback
positions and exact signed fallback bytes. Current authoring continues
to require the current token and exact active provider pins.

The [archived link validator](../src/server/bootstrap_projector_equivalence.rs)
matches the complete stored and emitted rendering bodies. The
comparison retains the exact scanner and quoted-token reader, checks
the original vector requirements and preserves the archive's literal
token grammar. The [independent byte replay](../build/server/tests/unified_stdlib_vector_e2e.py)
checks rendered Rust and refusal of truncated or mismatched inputs.

The [detached bootstrap source rewrite](../src/server/bootstrap_projector_equivalence.rs)
has no published binding or incoming obligation. The comparison lowers
its immutable implementation as an explicit test root and checks that
the released entry's call graph is preserved. The emitted and stored
bodies retain the three signature selectors, the ordered rewrite table
and exact byte-vector requirements. Native observations cover quote
and escape handling, invalid inputs and byte-preserving output.

The [archived schema renderers](../src/server/framing_schema_comparison.rs)
have separate source-to-native evidence for ten rows. The comparison
checks the complete source, exact obligations and selected vector
requirements with the original schema tables. Native observations for
two rows exercise scalar and repeated fields and invalid inputs.
Typed, guarded U8 column lookups match for the literal tag, kind and
cardinality data. Separate guarded length and byte lookups for the name
tables preserve every name in order and distinguish empty from absent
entries. The evaluator checks every published element and out-of-range
boundaries. The isolated scan step compares cursor advance, tag order
and byte accounting under the packed result of the archived wire-field
reader. It also checks the input cap and final byte count. Separate
typed cardinality fragments track ordered punctuation and defaults
for the exact archived branches, with name rendering success supplied
as an input. The value dispatch checks the original provider calls
and compares typed scalar selection and packed-varint transitions
against boundary cases. The complete bodies remain open in the
BodyHash inventory pending composition of the scan with shared views,
successive reads and nested rendering.

The [archived manifest-label reader](../src/server/framing_labels_comparison.rs)
matches its full stored and emitted bodies under the original
quoted-length scanner pin. The projection retains both shared suffix
calls, all validation checks and the exclusive output offsets.
Native O0 and O3 observations check exact output bytes on acceptance
and preservation of the output buffer on refusal.

The [archived index status updater](../src/server/framing_status_comparison.rs)
matches the stored and emitted bodies under the exact catalog caller
and comparator requirements. The comparison keeps the decreasing
`high - low` search interval over 41-byte entries. The archived
comparator and its exact contract receive a temporary shared 32-byte
key window of the exclusive buffer. The matching branch reconstructs
the next eight bytes as a little-endian offset. It writes one to the
last byte only when the supplied offset matches and the status was
zero. A changed window width is rejected. The independent native
witness checks the full result buffer after three updates and nine
refusals at each of O0 and O3. Active catalog publication and its
proof obligations remain open.

The adjacent archived index parser has a full source-to-native
comparison in the same module. It preserves the exact catalog and
comparator call requirements, the ordered writes and the partial
output on refusal. The O0 and O3 witness checks acceptance, refusal
and consumption of the packed entries by the status updater. The
isolated decimal transition compares BodyHash from both projections
and tests 2,048 inputs against checked Rust arithmetic. It observes
the next accumulated offset or refusal given a byte already read
within the loop bound. The complete canonical comparison still needs
to compose the shared windows, byte decode, decimal scan and progress
of the enclosing loop.

The [archived raw LZ4 block decoder](../src/server/framing_lz4_comparison.rs)
compares its one caller, shared input and exclusive output, and the
complete emitted decoder. The canonical path retains the sequence
guard and both bounded length-extension loops. It computes the same
unsigned two-byte distance in U64 before converting to the fixed
x86-64 index width. The copy reads from the current output when
a match overlaps. The final sequence retains its literal and exact
output-length checks. Native witnesses at O0 and O3 cover fixed
literal and match outputs and rejection of incomplete or
length-mismatched blocks.

For the [private reader helpers](../src/server/framing_projection.rs),
lower the published SPG reader entry point with its selected dependencies.
Keep both validators private. Compare the complete emitted predicates,
loop bounds and return paths, and reconstruct all six incoming call
obligations. The signature search matches its complete emitted function
and the published path through the catalog caller. Its canonical witness
keeps the width of the shared window, the comparator pin, and both
continuing updates of the decreasing interval.
The [packed span reader](../src/server/bootstrap_lengths.rs) reconstructs
all four original incoming obligations and compares the entire emitted
function. Its two groups of four U8 lanes occupy disjoint bit ranges
after shifting. The comparison canonicalizes each OR chain as checked
Usize addition. The sum of the lanes fits in 32 bits. It preserves the
Usize index computations, both lossless U64 conversions and the final
high-word placement. Repeated or misplaced lanes fail the rewrite.
Changing the final packing shift changes BodyHash. The independent
[encoder](../build/server/tests/bootstrap_length_reference.py)
reproduces the reference hash. This comparison covers the helper in
the historical Linux x86-64 closure. The callers still owe slice
bounds and active-package verification.
The [varint decoder](../src/server/bootstrap_lengths.rs) compares its
complete emitted loop under eleven direct obligations. It preserves the
indexed read, seven-bit mask, computed shift, OR update and increment in
that order. The canonical count uses a lossless Usize-to-U64 conversion
after multiplication. That conversion leaves the shift result and its
range requirement intact. The independent encoder reproduces BodyHash.
The comparison leaves validation of the varint field and the native
verification of a dynamic shift to separate checks.
The adjacent [wire field validator](../src/server/bootstrap_lengths.rs)
compares the complete emitted body under sixteen direct obligations.
It preserves short-circuit reads, the ordered cursor and accumulator
updates, the tenth-byte check, rejection of overlong encodings, and
the separate length-delimited and scalar exits. The shift count retains
its lossless Usize-to-U64 conversion and the terminal byte breaks before
the stride increment. The comparison also preserves the remaining-input
guard and both packed results. The independent encoder pins the full
BodyHash. Unified verification still needs separate evidence for the
dynamic shift and the guarded reads.
The [quoted length scanner](../src/server/bootstrap_lengths.rs)
compares its original emitted body and sole direct caller. The
canonical loop tests the slice length in its condition and moves the
right-hand cap check to a break before the first indexed read. This
preserves the short-circuit order and gives the counted loop one
progress bound. The comparison includes the empty-name exit, both
reserved dot names, the ordered byte predicates and the success length.
The independent encoder pins the full BodyHash. The comparison still
requires separate unified proof and admission.
The [bounded wire-span reader](../src/server/bootstrap_lengths.rs)
matches the target tag and verifies the remaining input before packing
its Usize offset and length into U64. The comparison checks its sole
direct obligation and the complete emitted loop. The Usize accumulator
passes losslessly through U64 for the word shift and OR, and returns to
Usize before the range check. The limit of 14 keeps the three seven-bit
payload positions in range. The independent encoder pins the full
BodyHash. The comparison keeps unified verification and admission
separate.
Its [field-byte caller](../src/server/bootstrap_path.rs) matches the
complete emitted loop and all three outgoing obligations. It passes the
shared fields slice and the U8 index to the exact packed-span callee.
The high word gives the start, and a U64-to-U32 word cast selects the
length. Widening both values preserves their Usize roles. The caller
appends the four length bytes before the record payload. Both append
sites retain their bounded shared ranges and original stdlib
specialization. The independent encoder reproduces the full BodyHash.
The borrowed call and specialized appends require separate unified
admission. The comparison leaves range and effect proof open.

The [verification-record writer](../src/server/bootstrap_path.rs) uses
that span for fields one through four. Its comparison retains the
versioned label, delimiter, payload view, closing quote and closing
bracket in order. The exact stdlib push has an exclusive byte-vector
operand and a U8 value. The final private check receives record range
`2..66` as its key and the assembled vector as a complete shared view.
The comparison checks all five outgoing dependencies and the incoming
caller. An independent encoder reproduces the full BodyHash. Admission
still requires effect, bounds and borrow evidence for the writes and
final verification call.

The [framing UTF-8 scanner](../src/server/bootstrap_utf8_comparison.rs)
compares the complete historical emission and both incoming call
obligations. The independent BodyHash preimage preserves the lead-byte
ranges, truncation guard, first continuation restrictions and counted
continuation loop. The active named comparison restamps type-position
`Usize` as `USize` and retains the decoded operations. The native
comparison covers all one- and two-byte inputs, selected malformed
continuations, every Unicode scalar and each encoded scalar with its
last byte removed. It compares results at O0 and O3. The callers
remain separate inventory entries.

The [framing decimal emitter](../src/server/framing_decimal_comparison.rs)
matches the complete historical Rust body, eleven incoming direct
obligations and the exact outgoing U8 vector clone and push bindings.
Its [independent encoder](../build/server/tests/framing_decimal_reference.py)
preserves the signed magnitude calculation, array writes, descending
digit reads and both push sites. The [assembled native
witness](../build/server/tests/unified_first_block_e2e.py) separately
compares the active emitter with signed and unsigned formatting over
its boundary words and arbitrary prefix bytes.

The [framing JSON emitter](../src/server/framing_json_comparison.rs)
matches its thirteen incoming direct edges and four outgoing edges.
The UTF-8 scanner is an exact direct call, and clone, append and push
are the archived U8 vector requirements. The independent BodyHash
encoder preserves the invalid-input empty return, the prefix copy,
ordered short escapes, lower-case hexadecimal escapes and fallback
byte output. The archived callers still have their own classifications.

The [generic fixed-integer comparison](../src/server/fixed_integer_comparison.rs)
checks the three exact portable `stdlib` bindings for checked addition,
subtraction and multiplication against independently encoded canonical
bodies. The comparison envelope uses `callable_form` equal to
`fixed_integer_option`, synchronous callable kind, parameters
`["T", "T"]` and result type `"T"`. The form means the first
parameter reads a shared `FixedInteger<T>` receiver, the second
passes `T` by value and the callable wraps the arithmetic result in
`Option<T>`. The type variable ranges over signed and unsigned
fixed-width integer types of 8, 16, 32 and 64 bits. A single returning
checked add, subtract or multiply may reference the two parameters by
position. The order of those positions remains in BodyHash. The Rust
emission check covers the receiver read and the mapping of arithmetic
overflow to `None`. The unified FUNCTIONS gate rejects this comparison
form for both staged and published rows.

The [generic vector comparison](../src/server/stdlib_vector_comparison.rs)
checks the full historical emission of the three selected portable
`stdlib` providers. The clone allocates for the shared slice and clones
each element in order. A failed insertion calls the archived
`builtin.trap` under its exact package version, signature and
required contract. The append reserves the source slice length before
cloning into the exclusive destination, and the push reserves one
slot and moves the supplied value. The comparison checks the clone's
allocation runtime and exact persisted call obligation. The
[independent encoder](../build/server/tests/stdlib_vector_reference.py)
reproduces the three canonical bodies with positional parameters and
the clone's exact package requirement.

The [decimal record comparison](../src/server/stdlib_decimal_comparison.rs)
checks the portable `stdlib.decimal_digits` and `stdlib.write_decimal`
definitions. The constructor uses full-width unsigned quotients and
differences before converting the twenty ASCII bytes in descending
place order. The wrapper uses the original two local call obligations
to create the exact archived record and pass it by value with an
exclusive destination borrow to the suffix writer. The independent
encoding uses the archived record TypeHash, exact implementation and
contract pairs, and the unified pointer-width result spelling. The
active publication's layout and repinned calls have separate evidence.
The same comparison checks `stdlib.to_string` with the archived
writer, append and trap requirements. It verifies the original
twenty-byte buffer, the writer's suffix offset, the exact shared slice
and the move into UTF-8 conversion. The two abort sites reach one
archived trap obligation. Three outgoing obligations for this wrapper
join the existing two for the nested writer.

The [owned UTF-8 comparison](../src/server/stdlib_owned_text_comparison.rs)
checks the exact historical copy, string append and scalar append.
The copy allocates from the shared byte length. The string append
separates the shared suffix from the exclusive destination, takes
the destination's allocation and reserves additional capacity before
copying. Both pass the allocation by move into the UTF-8 conversion
and use the same exact archived trap for append and conversion
failure. Scalar append encodes a character into four local bytes and
passes the resulting shared UTF-8 view to the archive's string append.
The comparison checks the five historical call obligations and the
allocation and text operations emitted alongside these functions.

The [V15 dependency manifest comparison](../src/server/framing_manifest_comparison.rs)
checks the private matcher and its two incoming call obligations.
It retains the short-input guard, the fixed prefix, and the complete
suffix literals for the five historical selectors. Its canonical
comparison lowers the unguarded final match to ordered scalar tests
and a false default. The comparison retains the exact manifest bytes,
including each permitted version string and final line feed.

The [framing literal renderer](../src/server/framing_literal_comparison.rs)
retains the original wire and continuation guards, the U64 payload mask
and dynamic shift, signed magnitude and descending decimal output.
The comparison expands the local OR update and guarded digit loop
without changing their input or output byte order. It resolves the
one incoming and three outgoing obligations under the archived vector
bindings. The unsigned U64 remainder uses the existing canonical
node with a nonzero literal divisor.

The [opaque payload renderer](../src/server/framing_payload_comparison.rs)
compares the archived packed wire-span calls with exact shared input,
by-value cursor and by-value U8 tag. The exact JSON renderer can borrow
a shared format binding as well as a bounded window, keeping the
complete prefix borrow until the owned replacement is returned. The
Base64 projection preserves the three-byte stride, guarded reads and
padding, using U64 lanes and Usize alphabet indices on the x86-64
comparison target. The call comparison adds no active admission.

The [archived enum declaration renderer](../src/server/framing_enum_comparison.rs)
preserves the checked outer and nested wire boundaries, the original
packed-field and identifier calls and all three vector requirements.
The identifier call binds its shared input and by-value mixed-case flag
to the exact archived contract. The variable-step loop checks its
original guard before reading each variant. The payload projection reads
the selector once and renders an empty payload list, I64 or U64
according to the original field. The native observations check the
ordered JSON bytes, rejected frames, and the variant count boundary at
O0 and O3. The borrowed calls keep their comparison-only scope.

The [archived map-entry renderer](../src/server/framing_map_comparison.rs)
keeps the original string and unsigned number paths and all their
stored call obligations. Its JSON call borrows a bounded shared
input window and the complete current byte vector as the prefix.
The fresh result then replaces that same local. This replacement
is allowed in the comparison only under the exact JSON implementation
and contract. The varint reader retains its shared suffix argument,
and the decimal emitter retains the unsigned number, false signedness
flag and shared prefix. The model keeps borrowed direct calls
outside unified FUNCTIONS admission.

The [archived field-type renderer](../src/server/framing_type_comparison.rs)
has full historical emission and exact call-obligation checks plus
native observations for literal and constant-reference encodings.
The borrowed comparison accepts the packed-field reader's shared
byte slice and by-value Usize cursor with U64 result under its
exact archived implementation and contract. The existing U8
packed-span signature retains its own exact pin. The renderer
comparison preserves U64 shift and mask operations and the
ordered emitted vector calls. Both signatures remain subject
to the existing comparison-only admission gate.

The [compiler row projector](../src/server/bootstrap_projector_equivalence.rs)
reverses the historical emitter's call adaptations for its eight exact
direct calls and its two stdlib vector bindings. The historical and
authored paths compare the full normalized body with the original pins.
The comparison excludes the separate repinning that produces the active
publication identity. The [balance example](../src/server/balance_projection.rs)
uses its own local scalar call catalog. Preserve the required contract
and reproduce the caller's verification context. The canonical body's
decoded scalar IR must match the historical proof input, including
the early return and the order of the four arguments.

The [bootstrap call test](../src/server/bootstrap_calls.rs) checks
site multiplicity independently of the resolved edge set. Match the
operands and traversal order of the private validator calls and each
reachable `stdlib.to_vec` call against the historical emitter. Check
the shared slice adaptation, the generic clone loop, the owned vector
result and the exact failure path. Reconstruct the stored obligations
for every caller, including private code outside the emitted closure.
An unreachable site has no emission evidence. The scalar package call
cannot encode the generic signature or the change in ownership, so
these checks alone cannot change a caller's classification.

Each unresolved bootstrap row also records a `callable_probe`. It
contains the first diagnostic from the callable projection, including
the source location when available, or the candidate BodyHash if that
projection succeeds in isolation. Keep this evidence separate from the
classification. A successful probe still needs a historical witness.
The inventory test repeats the probe and checks its recorded value.
The Python summary groups equal diagnostics across source locations.

Run the inventory and the independent completeness check from the repository root.

```sh
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib published_rows_tests
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
python3 -B tools/check_unified_coverage.py --require-complete
```

A green inventory test establishes accurate accounting. The second command
fails while any executable body has insufficient evidence. Use the
`LLMLANG_EQUIVALENCE_SNAPSHOT_REGENERATE=1` environment variable only when
deliberately updating the reviewed inventory, then repeat the test without it.

### Fixed-width complement coverage

The proof IR dispatches `not` on the operand type. The canonical projection
now keeps the distinction between `logical_not` and `bitwise_not`. Six
additional published float bodies have matching BodyHash values across
both readers. The two `copysign` bodies also match an independent authored
tree constructed from the expected masks and exact callee pins without
using either reader. Their runtime observations preserve signed zero and
NaN payloads. The four F80 rounding bodies exercise the exponent carry
boundary at both signs of 1.5. The standalone complement oracle checks
all input bytes as both signed and unsigned words, plus wider boundary
cases through U128. These observations supplement the hash comparison.

Two more bodies, F32 and F64 truncation, use a single bare integer
alongside a typed unsigned word in comparisons or checked subtraction.
The projection preserves their resolved types and operand order.
Independent native truncation vectors include signed zero and the
mantissa-width boundaries. The solver test
`z3_word_complement_and_contextual_literals_match_truncation_bits`
compares the F32 word logic across the historical proof model, the
canonical oracle and host results. The solver channel uses the
existing opt-in float test configuration.

### Deep typed bodies

Four additional libm bodies reached depths 27, 28, 32 and 33. Both
frontend paths produced the same depth and matching BodyHash for each
body with the separate validated envelope budget. Together with the six
complement and two contextual literal cases, these brought the number
of matching float rows to 102 before the following increment.

### Private callees and conditional word expressions

The comparison now covers **105 of 113** selected float rows. Two
private helpers use arithmetic on the bit-only U128 type, one named
call requires a distinct public contract and five source bodies lack
a historical lowering. Each of these eight rows remains a separate
gap in the package-wide inventory.

The test catalog reads portable, synchronous, monomorphic functions
from one validated package. A direct `call` retains both hashes exactly
as stored. Its implementation and provided contract must exist locally,
and the required contract must match exactly. Named calls additionally
need a portable interface binding. No target-only fallback or invented
name for a private helper is allowed. Both readers project the caller
against these signatures and compare its BodyHash.

Both readers use the same name resolver. To prevent a shared mistake
from counting as a match, every projected call must have a stored
`call_compatibility` obligation with the exact caller, implementation
and required contract. This checks identity, without granting proof
credit for a stored obligation. In particular, `abs_f80` calls
`copysign_f80` through the public requirement `64c40369…` while the
definition provides `ddcedde4…`. The current direct-call catalog
cannot express the binding proof for this pair. Keep the public
requirement intact and classify the caller as `NOT_REPRESENTABLE`.
The regression recreates the earlier substitution and requires the
independent edge check to reject it even if both hashes agree.

Runtime evaluation separately follows the exact pairs found in the
lowered expressions, including nested arguments. The traversal rejects
a cycle, a missing pin or a callee that cannot be projected. For
`sqrt_f64` all four private callees project and the published code
agrees with host square roots on 11 vectors. The body of `sqrt_f80`
matches across both readers, but execution remains blocked on U128
arithmetic in two helpers. The test requires that refusal.

The portable `sqrt_f16` and `from_f64_f16` functions use a conditional
bit after a fixed shift. The [conditional word rule](implementation-073-075-ast.md#conditional-words-in-bit-expressions-018)
admits the pure operands. Independent rational evaluation checks 13
square roots and 12 conversions, including subnormal boundaries,
ties, signed zero, infinity and NaN. The tests cover the portable
implementations only.

The [optional solver workflow](../../.github/workflows/llmlang-solver-verification.yml)
runs the five float channel tests with the pinned tools. It checks each
test name so a renamed filter cannot silently skip a comparison.

The following increment notes preserve the earlier observations, counts and
runtime experiments. The current decision rule and inventory above supersede
their original row classifications.

### Named float calls and mixed operands (historical increment)

The original snapshot's two dominant NOT_REPRESENTABLE reason groups — 41
rows with "named float calls outside the libm F80 conversion projections"
and 45 rows with "float operations require float operands" — are
systematic gaps of the float projection, not isolated refusals. The
closure below admits the resolved named float calls end to end and
reclassifies the mixed-operand group with the verified per-row causes;
every status change is re-derived by the same state machine and pinned in
the inventory and the snapshot.

**The resolution mechanism.** A same-package qualified call spelling in a
stored body (every affected libm row spells its callees `libm::…`) is a
package call the historical admission resolved through the package's own
interface and binding rows. The classifier resolves the spelling through
those rows exactly like the production interface-call resolution: the
interface row by name, the binding in the production order (the portable
binding first, any other binding otherwise), the exact callee
implementation row, and the contract that callee row itself commits to as
the pin's required contract. The resolution table therefore never keys by
a spelling or alias: the pin is the exact (callee implementation,
required contract) pair, and the callee's float call signature enters the
authorized `FloatCallCatalog` under that pair.

```mermaid
flowchart LR
    SRC["Stored body<br/>(named libm::… calls)"] --> RES{"Spelling in the<br/>resolution table?"}
    RES -->|no| FAIL["Lowered as a named call:<br/>the projection fails closed<br/>(the existing refusal)"]
    RES -->|"yes, not an F80<br/>integer conversion"| RW["Rewrite into the exact<br/>call(implementation, contract, …) spelling"]
    RES -->|"F80 integer conversion<br/>(to_/try_to_/from_X_f80)"| KEEP["Keep the spelling:<br/>the dedicated conversion<br/>node consumes it"]
    RW --> LOW1["Proof-fragment lowering<br/>(historical path)"]
    RW --> LOW2["Canonical-projection lowering"]
    LOW1 --> PRJ["project_float_ir_with_calls<br/>over the exact catalog:<br/>FloatDirectCall nodes"]
    LOW2 --> PRJ
    PRJ --> HASH{"BodyHash of both<br/>paths equal?"}
    HASH -->|no| REF["NOT_REPRESENTABLE:<br/>the mismatch fails the check"]
    HASH -->|yes| CLO{"Resolved closure:<br/>acyclic, every callee<br/>projects?"}
    CLO -->|no| REF2["NOT_REPRESENTABLE:<br/>the first refusal names<br/>the callee and its gap"]
    CLO -->|yes| ORC["Oracle evaluates the<br/>direct calls through the<br/>pinned callee bodies"]
    ORC --> EQ["EQUIVALENT"]
```

Figure: the resolved named float call path. The rewrite runs on the
parsed body before both lowerings, so the two paths lower the identical
resolved source and the BodyHash comparison continues to compare their
canonical ASTs of the same body — the review discipline of the previous
increment stays intact for every newly EQUIVALENT row. An unresolved
spelling, a cyclic resolved closure and a callee that does not project
all fail closed with named reasons; the old frontend's verdict (the
proof fragment) is checked first, so a body the historical lowering
cannot lower keeps UNSUPPORTED_BY_OLD_FRONTEND regardless of the closure.

**Oracle evaluation of the resolved calls.** The oracle's
`FloatDirectCall` evaluation looks up the pinned callee's projected
canonical body, computes the projected arguments, binds them into the
callee's parameter scope and runs the callee's statements — the callee
evaluation is the reference channel R evidence of the channels table,
over bodies that project through the same float fragment. The classifier
supplies the callee table over the body's resolved closure: every callee
the body transitively names, walked in sorted spelling order with a cycle
check, each callee projected once (cached by pin) through the same
catalog, and the first deterministic refusal recorded when a callee does
not project. A resolved call whose callee body itself resolves further
calls evaluates recursively; the closure's acyclicity is what bounds the
recursion.

**The closed rows (9).** The rows whose whole resolved closure projects
and evaluates:

| Row | Signature | Closure |
| --- | --- | --- |
| `libm.abs_f16`, `libm.abs_f32`, `libm.abs_f64`, `libm.abs_e4m3fn`, `libm.abs_e5m2` | `(value: F…) -> F…` | `to_bits_X` and `from_bits_X`, each a `bitcast` body |
| `libm.copysign_f16`, `libm.copysign_e4m3fn`, `libm.copysign_e5m2` | `(magnitude, sign) -> F…` | the same bitcast bodies over explicit sign masks |
| `libm.fabsl` (the `abs_f80` row) | `(value: F80) -> F80` | `copysign_f80`, whose body is the F80 word operations |

The five absolute-value rows clear the sign bit through
`from_bits_X(to_bits_X(value) & mask)`; the three two-argument copysign
rows combine the magnitude's cleared value with the sign's sign bit;
`fabsl` delegates to `copysign_f80`, whose body is
`f80::sign_exponent`/`f80::significand`/`f80::from_words` over bitwise
masks. All nine evaluate on the zero arguments through their pinned
callee bodies and compare BodyHash equal across both lowering paths.

**The classification of the remaining 77 rows.** The construct census of
the 45 "float operations require float operands" rows: every one of them
is a pure word computation in a float-typed surface — the F80
decomposition rows (`f80::sign_exponent`/`f80::significand` over word
arithmetic), the bitcast-based format conversion rows, and one stdlib
`(U8) -> Bool` range predicate — and none of them mixes a float and an
integer operand in one operation. Per lang.md these word operations are
language-defined (the F80 canonical words, the small-format bit
operations with exact payload preservation), and the sources spell them
explicitly: there is no implicit float–integer conversion to insert an
explicit conversion node for, and no source-side cast is missing. The
refusals are the float-fragment projection's construct coverage — the
first failing construct per row is a word ordered comparison (47 rows
including the two `is_finite` Boolean rows), an unsuffixed integer
literal (2 rows: the truncation bodies' `exponent < 1023` and
`exponent < 127` guards), or a bitwise word negation (2 rows: the
`copysign` bodies' `& !sign_bit`). Admitting them needs the float-IR
projection's dispatch to carry the existing canonical nodes on word
operands — ordered `Compare` operators, `CheckedArithmetic` subtraction,
and a bitwise word-negation form — which is an edit to the canonical AST
projection and a separate AG-3 increment; here the rows keep
NOT_REPRESENTABLE with the refined reasons that name the missing
constructs (fail closed, nothing repaired silently).

The 41 named-call rows split accordingly: the 9 closed rows above, the
2 Boolean rows whose own bodies hit the word-comparison gap, and 30 rows
whose resolved closure reaches a callee that does not project — the
recorded reason names the first refused callee by spelling and its
underlying gap (for example `floor_f64`/`ceil_f64` through `trunc`,
the small-format widening wrappers through `to_f64_f16`/`from_f64_f16`,
and `round_ties_even_f64` through `trunc` and `abs_f64`).

**What did not change.** The 21 previously EQUIVALENT rows keep their
statuses: their only named calls are the F80 integer widening spellings
(`from_i64_f80`, `from_u64_f80`), which the resolution deliberately
leaves to the dedicated conversion-node projection. The 5
UNSUPPORTED_BY_OLD_FRONTEND rows keep their verdicts: the resolution
never changes what the old frontend can lower. The oracle refusals for
unmodeled registered primitives, budgets and undefined semantics are
untouched; a `FloatDirectCall` outside the resolved closure still fails
closed under its own wire spelling.

### The comparison table of failures

| Failure | Test behavior |
| --- | --- |
| Oracle diverges from a vector | the test panics with the vector id and both observations |
| Oracle diverges from a runtime result | panic with the vector id (NaN class mismatches included) |
| Oracle diverges from a reference outcome | panic with the fixture name |
| Coverage assertion fails | panic printing the full coverage trace |
| A published float row changes hash or status | the inventory test panics and names the row |
| A new unsupported canonical node reaches the oracle | `Unsupported`/`PrimitiveCall` error naming the wire node; a primitive call whose reference carries no modeled floating outcome (the trap boundary, syscalls, non-floating source operations) keeps the fail-closed `PrimitiveCall` refusal with the node name and reference, while the modeled floating outcomes evaluate through the carried operand (coordinator decision, 2026-12-12); a resolved `FloatDirectCall` whose callee is outside the supplied closure keeps the fail-closed `Unsupported` refusal under its own wire spelling |
| A loop exceeds the unroll budget | `Budget` error naming the loop form |
| Noncanonical F80 words or undefined semantics | `Invalid` error; proof-mode conversions outside their fits precondition fail closed |

### The increment-2 channels: Z3 concretization and native execution

Increment 2 (implemented locally; every test `#[ignore = "requires Z3"]`,
outside Required CI by the owner decision of 2026-12-12) wires the two
remaining evidence channels into the same observation comparison:
`draft/src/server/float_channels_tests.rs`.

**Channel Z — the Z3 proof model, concretized.** The fixture bodies lower
through the proof-fragment reader and expand symbolically with
`floating_body::Body` exactly like a proof job (same `functions`/`contracts`
job shape, same `Formula` terms), without contracts or call closures. Each
input fixes to a decimal spelling through a bit equality against the typed
literal (`Formula::apply "=", Formula::word`-style constants); the body's
constraints and the word-definedness obligations join the assertions as
path implications (a path whose guard returned already imposes nothing);
`Solver::check` returns `sat` with a model and the output's `get-value`
describes through `floating_terms::describe`. The comparison follows the
observation criterion: exact bits everywhere, the NaN class only for
computed F32/F64 NaNs (Z3's NaN payloads are unconstrained), and the F80
word pair normalized to its 80-bit canonical form. The fixtures are the
monomorphic float bodies (a guarded F64 arithmetic body, an F32
cast-and-negate body, the registered square-root primitive body — the Z3
model assumes the guarded floating provider while the oracle re-derives
the correctly rounded root), plus the two published word bodies
(`checked_u64_source`, `try_to_i32_f80`) with decimal-exact F80 fixations
whose pinned (sign_exponent, significand) pairs the test re-derives
independently.

**Channel N — the native execution path.** The test authors a
dependency-free float package on the server (`create_package` →
`apply_change_set` → `verify_workspace` → `commit_workspace`), builds it
for `linux-x86_64` through `build_package`, links a rustc harness against
the artifact (`--extern llmlang_native=…`, the end-to-end precedent of the
published MCP flow), runs it, and compares every printed result's bits
against the oracle over the same inputs. The harness exports cover F64
add/subtract/negate, F32 division (including the exact subnormal midpoint
tie `2^-149 / 2` that rounds to zero under nearest-even) and the U32-to-F32
bit reinterpretation with a payload NaN.

**The mutant control.** Each channel must detect four injected divergences,
asserted as expected gaps rather than assumed:

| Mutant | Injection point | Detection |
| --- | --- | --- |
| Operand swap | the expanded body (`y - x` against the oracle's `x - y`) | the Z and N channels observe different bits from the oracle |
| Lost sign | the expanded body (`x` against the oracle's `-x`) | the same |
| Ties-away rounding | the rounding mode of the observation: Z3 `fp.div roundNearestTiesToAway` on the exact F16 subnormal midpoint `2^-24 / 2`; the ties-away expectation against the N harness's nearest-even result | nearest-even rounds to zero, ties-away keeps the smallest subnormal — the gap is visible |
| Non-canonical NaN | the observation criterion: demoting the exact payload observation of a through-bits NaN (`bitcast::<U32, F32>` of `0x7fc00001`) to the class-only form | the oracle commits the exact payload; the demotion is visible. The computed F32 division NaN stays class-only in both channels and its payload differs from the canonical NaN on this target, which is why the criterion is class-only there |

**Limitations.** The Z channel runs on the local Z3 4.8.12 (the same
executable the proof jobs trust through `z3_solver`); the N channel builds
and runs on Linux x86-64 only and its harness exercises the compact
formats through the std types (the software F16 tie case runs through the
O and RT channels instead). Both channels observe value-level agreement on
their fixture set; they do not widen the published-row inventory or the
NOT_REPRESENTABLE classification.

## Alternatives and trade-offs

- **Reuse `convert_bits`/`exact_round` instead of re-deriving**: rejected —
  the oracle would share bugs with the admission library and the 018
  evidence would be circular.
- **Compare raw bits everywhere**: rejected — computed F32/F64 NaN payloads
  are implementation-defined, so bit equality would fail spuriously or
  force the oracle to hard-code one platform's payload.
- **Drive the runtime channel through compiled native packages in increment 1**: rejected for
  increment 1 (the in-process `include!` types already give the exact hosted runtime
  semantics without a toolchain); implemented as the increment-2 N channel through
  `build_package` and a linked rustc harness.
- **Inventory statuses recorded without re-derivation**: rejected — recorded
  claims rot; the test re-derives every status and pins the hash.

## Evidence from the earlier increments

Verified locally (awaiting Required CI): 1091/1091 oracle-vector
agreements across all six formats including every rounding tie and NaN
class; 937 runtime agreements (std f32/f64, the software small floats, the
x87 F80 pair) with 154 recorded skips; control-flow agreement with
hand-written references over guard, tail if, temporary join, let-else,
discard-try, guarded match, counted while, array family and the two
published F80 bodies; the coverage trace (68 then branches, 96 else
branches, 9 authored match arms over 12 structural entries, 80/80
temporary joins, 15 loop iterations); the 113-row inventory
(21 EQUIVALENT, 87 NOT_REPRESENTABLE, 5 UNSUPPORTED_BY_OLD_FRONTEND)
re-derived and hash-pinned.

Verified locally by increment 2 (executed against Z3 4.8.12 on Linux
x86-64, `--ignored` runs of `float_channels_tests`): the Z3 proof model
concretized under exact input fixations agrees with the oracle on the
guarded F64 arithmetic body, the F32 cast-and-negate body, the registered
square-root primitive (the Z3 model assumes the guarded provider, the
oracle re-derives the correctly rounded root) and the two published word
bodies over decimal-exact F80 fixations; the native channel authors,
verifies, commits and builds a float package, links the rustc harness and
agrees with the oracle on F64 add/subtract/negate, F32 division (with the
exact subnormal midpoint tie) and the U32-to-F32 payload reinterpretation;
all four mutants (operand swap, lost sign, ties-away rounding, demoted
NaN) open visible gaps on both channels.

Not verified by this increment: value-level equivalence of the 87
NOT_REPRESENTABLE rows (their canonical projection or evaluated fragment
rejects them — the failure mode is recorded, not repaired); float bodies
of packages other than libm; per-row runtime execution of published
bodies; the `EQUIVALENT` rows' full input spaces (the oracle runs parsed
zero arguments mechanically; their primitive-level agreement rides on the
vector suite); performance of the rational engine (irrelevant for a test
suite). The increment-2 channels are local evidence only: they are
`#[ignore = "requires Z3"]` and outside Required CI by the owner decision
of 2026-12-12, and their N-channel F80 coverage is deferred (the harness
exercises the compact formats; the F80 pair rides the O, RT and Z
channels).

Verified locally by increment 3 (awaiting Required CI): all 602 shipped
rows (seven published packages plus ten example packages) carry an
explicit classification through the package-wide state machine — 39
EQUIVALENT, 92 NOT_REPRESENTABLE with named AG-3 reasons, 22
UNSUPPORTED_BY_OLD_FRONTEND and 449 NATIVE_ROW — pinned by the committed
snapshot with the libm float inventory reproduced exactly (30/78/5). The
equivalence evidence covers the canonical channels (projection plus
zero-argument oracle evaluation) for the EQUIVALENT rows; the NATIVE_ROW
families' evidence remains compilation and execution, which this test
records as a class but does not itself execute. The named float call
closure (the section above) re-derived the classification over the
resolved call resolution: nine rows closed through their pinned callee
bodies, the remaining float rows carry the refined per-row refusal
reasons, and both the inventory and the snapshot were regenerated from
the same derivation.

## Questions recorded at the earlier increments

- The float proof-IR reader rejects ordered word comparisons in float
  bodies, so bodies like the published checked conversions project only
  through the authored surface. Closing the reader gap (or deciding the
  reader stays proof-only for word bodies) is a separate decision.
- The named float calls now resolve through the exact call catalog (the
  section above); the rows that stay NOT_REPRESENTABLE through them fail
  because a resolved callee does not project — the same float-fragment
  construct coverage as the direct refusals. Admitting the remaining
  rows needs the float-IR projection's dispatch to carry the existing
  canonical nodes on word operands (ordered comparisons, word
  subtraction, a bitwise word-negation form) and the dedicated integer
  literal forms, which is an edit to the canonical AST projection and a
  separate AG-3 increment.
- The F80 runtime channel exists only on x86-64 hosts; other targets run
  the F80 vectors oracle-only, and the test records that absence
  explicitly instead of failing.
- The registered source-operation primitives (`abs_*`, `is_nan_*`,
  `is_finite_*`) carry no operand name in their registry outcomes, so the
  float proof-IR projection admits only the square-root provider model and
  fails closed on the others; naming their parameter (or projecting them
  from the source operand) is a later decision.
- The scalar fixture estimator does not evaluate canonical integer
  conversion nodes or explicit failure paths, so scalar-projected rows
  using them (the stdlib absolute-value conversion, one calculator
  checked-arithmetic path) record the estimator refusal as
  NOT_REPRESENTABLE; widening the estimator is an AG-3 increment.
- The scalar channel supplies no call, layout or record catalogs, so
  scalar-admissible rows with internal package calls, `size_of` queries or
  record results record the missing catalog as NOT_REPRESENTABLE; supplying
  the authorized catalogs (as the production resolvers do) is a later
  increment.

## Artifacts

- Oracle: `draft/src/server/float_oracle.rs` (`#[cfg(test)]`)
- Channels Z and N: `draft/src/server/float_channels_tests.rs`
  (`#[cfg(test)]`, every test `#[ignore = "requires Z3"]`)
- Generator: `draft/build/server/tests/float_equivalence_vectors.py`
- Fixture: `draft/build/server/tests/fixtures/float_equivalence_core.json`
  (1091 vectors, generated at revision `b8210a76`)
- Tests (server crate, required CI): `canonical_float_primitives_agree_with_exact_rational_vectors`,
  `canonical_float_primitives_agree_with_runtime_types`,
  `canonical_float_control_flow_agrees_with_reference`,
  `published_float_rows_have_explicit_equivalence_status`,
  `equivalent_float_rows_match_body_hashes_across_both_paths`,
  `named_float_calls_project_and_evaluate_through_the_resolved_catalog`,
  `every_shipped_row_has_an_explicit_equivalence_classification`
- Package-wide snapshot: `draft/build/server/tests/fixtures/package_equivalence_snapshot.json`
  (602 rows, originally generated at revision `872ba352`, regenerated with
  the named float call closure at the revision that carries this section;
  regenerate deliberately with `LLMLANG_EQUIVALENCE_SNAPSHOT_REGENERATE=1`)
- Named float call resolution: `PackageFloatCalls`, `pin_named_float_calls`
  and the resolved-closure oracle evaluation in `float_oracle.rs`
  (`#[cfg(test)]`); the inventory test and the package-wide classifier run
  the same resolution.
- Tests (server crate, outside Required CI): `z3_proof_model_agrees_with_the_oracle_on_float_fixtures`,
  `z3_proof_model_agrees_with_the_oracle_on_word_fixtures`,
  `z3_channel_detects_injected_divergences`,
  `native_execution_agrees_with_the_oracle` (Linux x86-64)
- Reader visibility: `Reader`/`Tail`/`block` in `float_verification.rs`
  became `pub(crate)` for the test reuse; no semantics changed.
