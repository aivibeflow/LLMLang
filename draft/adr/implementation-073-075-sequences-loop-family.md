# ADR-073/074/075 implementation design — sequences, the counted loop family and indexed byte access

Status: implementation working specification, not a new accepted ADR. Baseline: 7066d8bf (branch `implement/adr-073-075`). Normative decisions: [073](073-unified-imports-and-foreign-calling-conventions.md), [074](074-bodyhash-and-duplicate-discovery.md), [075](075-content-addressed-binding-versions.md), [020](020-immutable-objects-and-implhash-calls.md), [050](050-function-target-scopes.md). Historical profiles are unchanged. The owner decisions in this document are dated 2026-12-12; everything else is implementation design subject to the plan's acceptance criteria. The experimental subset is not a production profile.

## Problem, objective and frame

The [canonical semantic AST](implementation-073-075-ast.md) closed the temporary-binding scheme for value-position control flow but had no loop statements, no mutable state and no indexed access. The published packages need exactly these forms: the stdlib `first_byte` traversal, the decimal digit writer's two counted loops, and the byte-level file-open path all store `while` loops with `Usize` counters, indexed reads and element writes in their stored bodies. Without them, every such body fails closed at projection and the canonical representation silently misses a whole semantic family the language already admits (RFC: `slice::len` reads the element count as `Usize` through a shared slice; `MutSequence<T>` exclusively borrows a mutable slice).

The objective of increment 1 is a closed, verifiable subset: counted `while` loops with an explicit termination measure in body identity, scalar mutable state through assignment places, and indexed element access over sequences and own arrays. Everything else in the loop family — `for`, `loop`, iterators, allocation-backed collections — stays fail closed for increments 2 and 3.

## Owner decisions (2026-12-12)

**A — the measure field is in identity.** The `while` node carries an explicit termination measure `{counter binding id, bound expression, direction (increment to bound)}`. Admission verifies the structural consistency of the carried measure with the condition and the body — not a counted-shape heuristic: the counter is incremented by exactly one `counter = counter + 1` assignment at the top level of the body, the condition contains exactly one comparison of the counter with the bound under an operator a growing counter eventually falsifies (`less`, `less_or_equal`), the counter is assigned nowhere else in the body, and no binding the bound references is assigned anywhere in the body. A change of the counter, the bound or the direction changes BodyHash; on the wire, a measure disconnected from its shape fails closed by re-derivation.

**B — `ScalarType::Usize` is its own type.** A 64-bit unsigned type with the full `2^64 - 1` range, not an alias of `U64`. Its arithmetic runs through the existing checked-arithmetic node (checked, with the language-defined overflow outcome). The wire spelling is `usize` for the bare scalar surface and `Usize` as an annotation and sum payload. Usize never enters the word surface: it is not a bit word, and word casts over it fail closed. It is the index and length type: `slice_len` produces it and `index` requires it.

**C — `for` is a primitive node of a later increment.** Increment 2 introduces `for` (node increment 2); increment 1 admits only the counted `while`. `for` and `loop` sources fail closed with their own diagnostics.

**D — assignment places.** `Assign { place, value }` with `Place { Local { id } | Element { base, index } }`. An element place is admitted only over an exclusive sequence (`MutSequence`) or an own local array; a write through a shared borrow fails closed. Assignment never creates a binding — the place must exist before the statement. Compound assignments (`+=` and siblings) desugar into the plain assignment whose value is the checked arithmetic of the place read and the assigned value — `i += 1` is exactly `i = i + 1` — and the desugar is admitted only when every place operand is a plain value read (a literal or a name), so the re-evaluation of the place is unobservable. `i = 1 + i` is a different identity from `i = i + 1`; the flipped operand order is a different algorithm and hashes differently.

## Nodes and rules

### Types

| Node | Wire spelling | Notes |
|---|---|---|
| `ScalarType::Usize` | `usize` (scalar wire), `Usize` (annotation, sum payload) | 64-bit unsigned, full range; checked arithmetic; not a bit word |
| `BorrowRole { Shared, Exclusive }` | `shared`, `exclusive` | the role is identity |
| `BodyType::Sequence { element, role }` | `Sequence<{element}>` / `MutSequence<{element}>` | collapse spellings: `ByteSlice`, `&[U8]` → shared `Sequence<U8>`; `MutSequence`, `BorrowedSlice`, `&mut [U8]` → exclusive `MutSequence<U8>`; the borrow-kind objects `{"type":{"slice":"U8"},"borrow":"shared"/"exclusive"}` collapse the same way |
| `BodyType::Array { element, length }` | `[{element}; {length}]` | exact decimal length, canonical separator `; ` |

Sequence and array elements are fixed-width scalar types other than the word-only `U128`; generic payloads, callable markers, sums, floats and records fail closed. The element scalarness is enforced at every surface where an element type arises: spelling parse, array-literal inference, and the parameter/binding annotations. All historical scalar, float, sum, record and callable spellings are byte-identical; the sequence spellings are additive.

### Statements

| Node | Wire | Semantics |
|---|---|---|
| `While { condition, body, measure }` | `while` | the counted loop; the measure is `{counter, bound, direction: increment_to_bound}`; a while never exits unconditionally |
| `Assign { place, value }` | `assign` | the place must exist; the value type must equal the place type; element places over exclusive sequences and own arrays only |
| `Break` | `break` | unlabeled exit of the nearest enclosing loop |
| `Continue` | `continue` | unlabeled next iteration of the nearest enclosing loop |

**Nested loops and boundary crossing.** Nesting is admitted structurally: each loop derives its own measure from its own top-level statements, and the deep scans of an outer loop treat the inner loop's assignments like any other nested assignment. `break` and `continue` bind to the nearest enclosing loop; the language has no labeled loops in this fragment (a label fails closed), so crossing a loop boundary is not expressible. A loop inside a closure fails closed (`loops are not admitted inside closures`), which also means a `break` or `continue` can never cross a closure boundary. An instruction after a `break` or `continue` in the same block fails closed by the existing unconditional-exit rule.

**Value forms in a loop condition.** A value-position `if` or `match` in a loop condition fails closed (`a loop condition cannot contain a value-position if or match`). The temporary scheme hoists a value form's statement before the enclosing statement; before a loop header that hoist would evaluate the form once instead of on every iteration, and the scheme cannot lift across the header. A once-computed condition bound to a local before the loop remains the admitted spelling of that semantics.

### Expressions

| Node | Wire | Typing |
|---|---|---|
| `SliceLen { operand }` | `slice_len` | operand carries a sequence or array type; result `Usize` |
| `Index { base, index }` | `index` | base sequence or array; index `Usize`; result the element type; bounds are a verification obligation, not admission |
| `ArrayLiteral { length, elements }` | `array_literal` | the ordered element list is the evaluation order and is identity; the length equals the element count and at least one element is required; all elements share the inferred element type |

Byte literals `b'x'` project to the existing `Integer { U8 }` node, exactly like `120u8`; the byte spelling is not identity.

### Normalization

Binding identifiers are assigned in traversal order by syntactic occurrence, never per iteration; the identifier scheme (user half-space and reserved temporary half-space) is unchanged, and loops introduce no temporaries. `Assign` creates no new bindings: a local place resolves against the current lexical scopes and fails closed when the name is undeclared (`assignment to an undeclared binding`). The counter assignment of a measure references an existing local. The measure derives structurally at normalization (the derivation returns the counter and the bound or fails closed with the precise reason), and validation re-derives it and compares it against the stored measure, so a wire-encoded `while` cannot carry a measure disconnected from its condition and body.

### Admission (validate_block)

Admission carries a loop depth and a closure flag. `Break` and `Continue` require a nonzero loop depth and mark the block as exiting unconditionally on every path. `While` requires a boolean condition, re-derives the measure, compares it with the stored measure, and validates the body under depth + 1; the loop itself never exits unconditionally, so the statements after it always run. `Assign` checks place existence, the element write surface (exclusive role or own array; a write through a shared borrow fails closed), the `Usize` index type and the value type. Element bounds are not admission: they are verification obligations for the proof backends, like the other numeric premises.

The closure flag fails closed on `While` (`loops are not admitted inside closures`) before any measure derivation runs, both on the wire path and — through an authored-shape scan — during normalization.

### Wire and identity

All new nodes ride the v1 envelope unchanged: additive `kind` variants under the strict codec, no field of any historical node changed, no new top-level body kind. The measure fields serialize inside the `while` node and therefore enter BodyHash; the wire round-trip is byte-exact, and the strict codec rejects unknown spellings, noncanonical integers and a tampered measure. Historical vectors stay byte-for-byte identical because every addition is a new variant or a new wire spelling that no historical encoding used.

```mermaid
flowchart TD
    subgraph source["Stored source body (syn)"]
        S["while / let mut / x = y / x += 1<br/>x&#91;i&#93; / slice::len / b'x' / &#91;0u8; 20&#93;"]
    end
    subgraph adapter["callable-source adapter (server)"]
        A1["lowering + fail-closed map<br/>(labels, for, loop, match, unsafe,<br/>deref/field writes, shared writes)"]
        A2["AuthoredStatement / AuthoredExpression<br/>(While, Assign, Index, SliceLen,<br/>ArrayLiteral, literals)"]
    end
    subgraph ast["Canonical AST (library)"]
        N1["normalize: ids in traversal order,<br/>+= desugar, measure derivation"]
        N2["Statement: While{measure} / Assign{place}<br/>/ Break / Continue"]
        N3["Expression: SliceLen / Index / ArrayLiteral"]
    end
    subgraph admission["Admission"]
        V1["validate_block: loop depth, closure flag,<br/>place surfaces, Usize index, types"]
        V2["measure re-derivation and comparison<br/>(wire tamper fails closed)"]
        V3["typed codec: byte-exact round-trip,<br/>strict spellings"]
    end
    subgraph identity["Identity and verification"]
        H["BodyHash (domain-separated,<br/>measure fields in identity)"]
        P["proof backends: bounds and<br/>termination premises (later)"]
    end
    S --> A1 --> A2 --> N1 --> N2
    N1 --> N3
    N2 --> V1
    N3 --> V1
    V1 --> V2 --> V3 --> H --> P
    A2 -. wire path (validated bytes) .-> V3
```

The proof-IR float fragment and its verification lowering are untouched in this increment: the float reader keeps failing closed on every loop form, and the loop bounds and element bounds become proof obligations only when the loop family reaches the verification integration increments.

## Source projection (callable-source adapter)

The callable-source adapter extends the admitted fragment with the loop forms and keeps everything else fail closed with precise diagnostics. Unsuffixed integer literals adapt to the surrounding fixed-width integer context (the other comparison operand, the declared binding annotation, the assignment place type, the `Usize` index) exactly like the dialect's scalar lowering, so the published bodies (`capacity < 20`, `let mut index: Usize = 0`) project verbatim. The sum constructors take their dedicated integer forms (`some_integer`, `option_none`) for integer payloads and the general `some`/`none` nodes for everything else. `slice::len(x)` is the only admitted qualified call. Exact record parameters resolve through the candidate package's own structure rows, mirroring the direct-call resolution.

Published-fixture coverage: the stdlib `first_byte` body (the traversal template: counted while, indexed needle comparison, plain `i = i + 1` increment) and the decimal digit writer (two counted loops, `first += 1` desugaring, element writes into the exclusive `&mut [U8]` parameter, record field reads, the `[...]` array literal) project from their stored `canonicalBody` strings and evaluate against independent references through the loop-aware estimators.

### Fail-closed map

Every rejection carries a precise diagnostic; the map below is the increment-1 contract.

| Rejected form | Diagnostic |
|---|---|
| generic callable bodies | `generic callable bodies are outside this projection` |
| `for` loops | `for loops are outside this increment; counted while loops are the admitted loop form` |
| `loop` statements | `loop statements are outside this increment; counted while loops are the admitted loop form` |
| labeled loops / labeled or valued `break` | `labeled loops are outside this projection` / `labeled or valued breaks are outside this projection` |
| match statements (constant-variant and or-pattern matches) | `match statements are outside this projection (constant-variant and or-pattern matches are a later increment)` |
| range slices (`&x[a..b]`) | `range slices are outside this projection` |
| qualified calls other than `slice::len` (iterators, allocation, `builtin::trap`) | `resolved interface calls are outside this projection (slice::len is the only admitted qualified form)` |
| uncounted `while` (no top-level `counter = counter + 1`, increment not by one, increment nested) | `a counted while requires exactly one \`counter = counter + 1\` assignment at the top level of its body` |
| condition without a falsifiable counter comparison | `a counted while condition must contain exactly one comparison of its incremented counter with the bound` / `... under an operator the increment eventually falsifies` |
| counter assigned more than once | `a counted while counter must be assigned only by its top-level increment` |
| bound assigned in the body | `a counted while bound must not be assigned in its body` |
| measure disconnected from its shape (wire) | `loop measure does not match its condition and body` |
| value form in a loop condition | `a loop condition cannot contain a value-position if or match` |
| loop in a closure | `loops are not admitted inside closures` |
| SIMD forms | outside the fragment (generic `expression outside the callable-source fragment`) |
| write through dereference / record fields | `writes through dereference are outside this projection` / `writes through record fields are outside this projection` |
| write through a shared sequence borrow | `a write through a shared sequence borrow fails closed` |
| assignment to a non-mutable or undeclared binding | `assignment requires a mutable binding` / `unresolved local reference <name>` |
| `break`/`continue` outside a loop; instruction after them | `break and continue require an enclosing loop` / `statement after unconditional exit in scalar subset` |
| `unsafe` blocks, atomics | `unsafe blocks are outside this projection` |
| generic or non-scalar sequence/array payloads, word-only `U128` elements | `sequence and array elements must be fixed-width scalar types` (and the word-only U128 rule) |

## Increments

1. **Increment 1 (this document).** Counted `while` with the measure field in identity; `Assign` with local and element places; `Break`/`Continue`; `SliceLen`, `Index`, `ArrayLiteral`; `Usize`; the sequence and array body surfaces with the collapse spellings; the callable-source adapter forms; byte-exact vectors; the loop-aware estimators.
2. **Increment 2.** The `for` primitive node (node increment 2) and `Loop`; iterator shapes over admitted sequences; range subviews with explicit bound premises; the proof-lowering integration for termination and element bounds.
3. **Increment 3.** Allocation-backed collections (`Allocation<U8>`, `Vector`), the trap boundary, and the remaining control forms (`match` over sequence shapes) with their ownership and cleanup semantics.

## Limitations and unresolved questions

- **Mutability on the wire.** The canonical `Let` carries no mutability field (the declared mutability is a source-level capture-role input, never identity by itself), so the wire cannot distinguish an assignment to a declared-mutable local from one to an immutable local; the source adapter enforces the mutable-slot rule, and the wire enforces place existence and the element write surface. A later increment that needs wire-level mutability must add it as identity, which changes BodyHash.
- **Measure redundancy.** The measure is derivable from the condition and the body, so it never changes identity independently; its role is to be explicit on the wire and to give the verifier the termination premise directly. The re-derivation comparison is the tamper gate.
- **Element bounds.** `Index` and element writes do not check bounds at admission. Until the verification increments, a bounds violation is a runtime failure of the admitted program, exactly as in the source language; the proof backends receive the obligation, not an admission gate.
- **Estimator budgets.** The test estimators unroll loops under a fixed budget (4096 iterations). Admission guarantees termination, so the budget is a harness runaway bound, not a semantics boundary.
- **Unresolved.** Whether `slice_len` should also admit borrowed iterators of increment 2, whether the measure direction should ever grow beyond `increment_to_bound` (a decrement direction changes the falsifiability rule), and how the element-bound premises compose with the contract language are left to the increments that introduce those forms.
