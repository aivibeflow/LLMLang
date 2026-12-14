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

`published_float_rows_have_explicit_equivalence_status` joins
`draft/packages/libm/functions.json` with `function_signatures.json`,
selects the 113 float rows, re-derives every status mechanically and
compares it against the committed inventory pinned by implementation hash:

| Status | Count | Re-derivation | Meaning |
| --- | --- | --- | --- |
| EQUIVALENT | 30 | proof fragment lowers, both the historical lowering and the canonical projection produce canonical ASTs with matching BodyHash values, the oracle evaluates the body on parsed zero arguments without unsupported nodes — for the resolved named float calls, through the pinned callee bodies | the row participates in the oracle channels; primitive agreement comes from the vector suite |
| NOT_REPRESENTABLE | 78 | lowers, but the canonical projection rejects the body, a resolved callee does not project, or the evaluated fragment fails closed | the reason names the failing step (word ordered comparisons, word subtraction or bitwise word negation in float bodies, unsuffixed integer literals, the failing callee of a resolved call, registered primitives, CPU queries) |
| UNSUPPORTED_BY_OLD_FRONTEND | 5 | the proof fragment does not lower the stored body | the old frontend has no form for the row |

A new, removed or changed row (any implHash drift) fails the test until it
is reclassified explicitly: the inventory is the fail-closed gate for
published float semantics.

### The package-wide state machine (implemented)

Increment 3 extends the explicit classification from the 113 libm float
rows to every shipped function row: the seven published packages
(`builtin`, `syscalls`, `darwin_io`, `stdlib`, `libc`, `linux_net`, `libm`)
and every example package under `draft/examples/`. The test
`every_shipped_row_has_an_explicit_equivalence_classification` classifies
each row through a fixed state machine, compares the whole classification
against a committed snapshot
(`fixtures/package_equivalence_snapshot.json`, one entry per implementation
hash with the status and the reason), and fails on any new, removed,
re-hashed or reclassified row. The test does not require 100% EQUIVALENT —
that is the AG-2 acceptance program — it requires that no shipped row is
left without an explicit classification (uncategorized = 0) and that no
classification drifts silently. Regeneration is deliberate: the test
rewrites the snapshot only under
`LLMLANG_EQUIVALENCE_SNAPSHOT_REGENERATE=1`, the same review precedent as
the pinned libm inventory.

The decision order follows the existing admission mechanisms, not a new
taxonomy: a row is classified by the mechanism that historically admits it.

```mermaid
flowchart TD
    ROW["One shipped function row<br/>(implHash, canonicalBody, signature)"] --> CI{"c_import?"}
    CI -->|yes| NR["NATIVE_ROW<br/>(ABI conformance)"]
    CI -->|no| FB{"canonicalBody is a<br/>foreign declaration?"}
    FB -->|yes| NR
    FB -->|no| FV{"float_verification::signature<br/>selects the row?"}
    FV -->|yes| FCH["Float channel: proof fragment,<br/>canonical projection, oracle<br/>(derive_status, increment 1)"]
    FV -->|no| NATV{"native operation, builtin<br/>source primitive or builtin<br/>runtime primitive?"}
    NATV -->|yes| NB["NATIVE_ROW<br/>(compilation and execution)"]
    NATV -->|no| UNS{"unsafe callable<br/>safety?"}
    UNS -->|yes| NB
    UNS -->|no| P{"The stored body parses<br/>as a function block?"}
    P -->|no| UOF["UNSUPPORTED_BY_OLD_FRONTEND"]
    P -->|yes| SC{"scalar_source::supported_signature<br/>selects the row?"}
    SC -->|yes| SCH["Scalar channel: canonical scalar<br/>projection + the fixture estimator<br/>over zero arguments"]
    SC -->|no| GEN{"Generic type parameters?"}
    GEN -->|yes| AG3["NOT_REPRESENTABLE<br/>(reason names the AG-3 debt)"]
    GEN -->|no| REC{"size_of layout query or<br/>record-typed result?"}
    REC -->|yes| AG3
    REC -->|no| AG3
```

Figure: the per-row decision order. The declaration boundaries (C imports
and foreign declarations) come first; the float family, the native
families and the parse gate follow in admission order; then the scalar
channel; and the final block records the AG-3 completeness debts with
named reasons. Every leaf is an explicit status: the machine has no
fallthrough to an empty classification.

Class semantics:

| Status | Meaning | Equivalence evidence | Channel |
| --- | --- | --- | --- |
| EQUIVALENT | The stored body projects through a canonical channel, the historical lowering produces the same canonical AST under the same schema and edition (matching BodyHash values), and the channel's oracle evaluates it on parsed zero arguments without unsupported nodes | two-path canonical AST agreement plus oracle evaluation | float machinery (increment 1) or the scalar channel |
| NOT_REPRESENTABLE | The canonical projection, the historical path's canonical AST, the channel oracle or the signature surface does not admit the row yet; the reason names the failing step and the AG-3 debt. A supported construct without a canonical AST on the historical path records the missing AST coverage and blocks EQUIVALENT, and a BodyHash mismatch between the two paths fails the check | recorded refusal, fail closed | the channel that refused |
| UNSUPPORTED_BY_OLD_FRONTEND | The old frontend has no form for the stored body (the proof fragment does not lower it, or the body is not a parseable function block) | recorded refusal, fail closed | the float channel for selected rows; the parse gate otherwise |
| NATIVE_ROW | Outside the canonical AST families by profile: foreign declarations, C imports, native-operation rows, builtin runtime primitives, unsafe ABI boundaries. The historical native rows stay authored spelling; their equivalence evidence is compilation and execution through the native runtime, not a canonical AST | build and execution on target | the native package path |

The float family gate is `float_verification::signature` itself: a row
whose typed signature surface parses (floats, plain integers, `Bool`,
`ExitStatus`) and that either carries a float type or uses a native
operation is processed by the increment-1 machinery exactly like the
inventory rows. This is why some non-libm rows (a scalar `Bool` predicate
with short-circuit operators, the libc `unsafe` wrappers with plain
integer surfaces, the zero-argument `() -> ExitStatus` example mains) are
float-selected and carry the float channel's verdict — including
UNSUPPORTED_BY_OLD_FRONTEND when the proof fragment has no form for their
bodies. The scalar family gate is `scalar_source::supported_signature`:
the row's surface converts through `into_scalar`, and the body uses no
native operation or source primitive. Its channel projects with
`project_canonical_source` (the total-scalar and overflow-option forms
included) and evaluates the projected statements with the existing scalar
fixture estimator — the scalar 018 channel — over zero arguments; the
estimator reports unsupported forms by panicking, and the classification
records the panic payload as the fail-closed reason. Like the float
channel, the scalar channel projects the historical lowering through
`project_historical_scalar_source` and requires the two BodyHash values to
match before EQUIVALENT: missing AST coverage on the historical path or a
hash mismatch is recorded as NOT_REPRESENTABLE. The scalar channel
supplies no call, layout or record catalogs, so a scalar-admissible row
whose body calls another function or queries a layout records the
unresolved reference as NOT_REPRESENTABLE, exactly like the float
channel's named-call refusals.

Snapshot verification numbers (originally committed with this increment at
HEAD `872ba352`; updated by the named float call closure below):

| Package | Rows | EQUIVALENT | NOT_REPRESENTABLE | UNSUPPORTED_BY_OLD_FRONTEND | NATIVE_ROW |
| --- | --- | --- | --- | --- | --- |
| builtin | 4 | — | — | — | 4 |
| syscalls | 358 | — | — | — | 358 |
| darwin_io | 10 | — | — | — | 10 |
| stdlib | 53 | — | 10 | — | 43 |
| libc | 23 | 3 | — | 8 | 12 |
| linux_net | 2 | — | 2 | — | — |
| libm | 134 | 30 | 78 | 7 | 19 |
| examples (10 packages) | 18 | 6 | 2 | 7 | 3 |
| **Total** | **602** | **39** | **92** | **22** | **449** |

The libm cross-check is asserted inside the test: the 113 float-marker
rows keep their inventory statuses exactly (30 EQUIVALENT, 78
NOT_REPRESENTABLE, 5 UNSUPPORTED_BY_OLD_FRONTEND), so the package-wide
classifier agrees with the increment-1 inventory. The 21 non-float libm
rows split into 19 NATIVE_ROW (the SIMD register-asm and vector-conversion
wrappers) and 2 UNSUPPORTED_BY_OLD_FRONTEND (the SSE-accelerated scalar
rows — dynamic bit extraction and CRC32 — whose `cpu_supports` dispatch
the float proof fragment does not lower; their portable fallback bodies
ride the same proof fragment refusal).

AG-2 accounting for this snapshot: mismatch = 0 (the committed snapshot
equals the re-derived classification), oracle_gap = 0 (every row a
canonical channel admits received that channel's verdict) and
uncategorized = 0 (the state machine is total; the test asserts a
non-empty status with a reason for every non-EQUIVALENT row). The 92
NOT_REPRESENTABLE rows and the 22 UNSUPPORTED_BY_OLD_FRONTEND rows are
attributed to AG-3 (AST family completeness) with named reasons. The
NOT_REPRESENTABLE reasons after the named float call closure are: 47 word
ordered comparisons or word subtraction refusals in float bodies, 26
resolved float calls whose callee does not project through the float
fragment, 2 unsuffixed integer literals in float bodies, 2 bitwise word
negation refusals in float bodies, 7 generic bodies (type variables and
the owner hash-to-body decision are not introduced), 2 dedicated `i64`
literal nodes, 2 record surfaces, 2 unresolved scalar calls or layout
queries, 1 scalar-estimator conversion gap and 1 scalar-estimator
checked-arithmetic refusal on the zero arguments —
47+26+2+2+7+2+2+2+1+1 = 92. The 22 UNSUPPORTED_BY_OLD_FRONTEND rows are
unchanged: the 5 inventory libm float rows, the 2 SSE-dispatched libm
scalar rows, the 8 libc `unsafe` integer wrappers and the 7 zero-argument
example mains. Closing any of these reasons is an AG-3 increment, not a
silent snapshot edit.

### Named float calls and mixed operands (AG-3 closure)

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

## What is verified and what is not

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

## Unresolved questions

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
