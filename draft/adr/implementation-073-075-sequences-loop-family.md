# ADR-073/074/075 implementation design — sequences, the counted loop family and indexed byte access

Status: implementation working specification, not a new accepted ADR. Baseline: 7066d8bf (branch `implement/adr-073-075`); increment 1 (the counted-while family), increment 2 (the for-owner family, owner decision, 2026-12-12) and increment 3 (the unconditional loop and the pull-iterator surface) are implemented on this branch. Normative decisions: [073](073-unified-imports-and-foreign-calling-conventions.md), [074](074-bodyhash-and-duplicate-discovery.md), [075](075-content-addressed-binding-versions.md), [020](020-immutable-objects-and-implhash-calls.md), [050](050-function-target-scopes.md). Historical profiles are unchanged. The owner decisions in this document are dated 2026-12-12; everything else is implementation design subject to the plan's acceptance criteria. The experimental subset is not a production profile.

## Problem, objective and frame

The [canonical semantic AST](implementation-073-075-ast.md) closed the temporary-binding scheme for value-position control flow but had no loop statements, no mutable state and no indexed access. The published packages need exactly these forms: the stdlib `first_byte` traversal, the decimal digit writer's two counted loops, and the byte-level file-open path all store `while` loops with `Usize` counters, indexed reads and element writes in their stored bodies. Without them, every such body fails closed at projection and the canonical representation silently misses a whole semantic family the language already admits (RFC: `slice::len` reads the element count as `Usize` through a shared slice; `MutSequence<T>` exclusively borrows a mutable slice).

The objective of increment 1 was a closed, verifiable subset: counted `while` loops with an explicit termination measure in body identity, scalar mutable state through assignment places, and indexed element access over sequences and own arrays. Increment 2 (implemented, owner decision, 2026-12-12) adds the primitive `for` traversal, the range view read, the borrowed-argument roles of interface calls and the closed allocation-owner family (`Allocation<U8>`, `Vector<U8>`, the seven admitted operations and the trap boundary), which the published `append_bytes` and `join` bodies need verbatim. Increment 3 (implemented) adds the unconditional `loop` with the structural rustc `!` divergence rule and the pull-iterator surface: the `Iterator` body types, the `iterator::from_fn` constructor whose pull is the zero-argument closure (the one admitted typed closure position beyond the discarded statement), and the `iterator::into_iter` consumption of owned iterables. What stays fail closed: iterator consumption (`next()` and `for` over an iterator value), generic iterator payloads, `from_fn` constructors inside closures, pull closures that yield element references, `split_first_mut`/`option::take`, `for` over a range object, generic bodies, non-byte owner elements, shared owner-borrow parameters, allocation operations beyond the closed list, match statements over sequence shapes and every proof-lowering path — each with its own diagnostic, for the later increments.

## Owner decisions (2026-12-12)

**A — the measure field is in identity.** The `while` node carries an explicit termination measure `{counter binding id, bound expression, direction (increment to bound)}`. Admission verifies the structural consistency of the carried measure with the condition and the body — not a counted-shape heuristic: the counter is incremented by exactly one `counter = counter + 1` assignment at the top level of the body, the condition contains exactly one comparison of the counter with the bound under an operator a growing counter eventually falsifies (`less`, `less_or_equal`), the counter is assigned nowhere else in the body, and no binding the bound references is assigned anywhere in the body. A change of the counter, the bound or the direction changes BodyHash. On the wire, a measure disconnected from its shape fails closed by re-derivation. The midpoint fragment uses `shrink_midpoint_interval` with the low binding as `counter` and the high binding as `bound`. It rederives `high - low` from `low < high` and the first binding `mid = low + (high - low) / 2` at fixed 64-bit USize. The two continuing arms must update exactly `low = mid + 1` or `high = mid`. The match-found arm exits the function and may not continue the current loop. The check rejects other mutations of the endpoints or midpoint. Under the guard, `low <= mid < high`, and each continuing edge preserves the ordering and strictly decreases the measure. Existing counted-loop encodings stay byte-identical. This check covers the measure and leaves the rest of the body subject to its usual verification and admission.

**B — `ScalarType::Usize` is its own type.** A 64-bit unsigned type with the full `2^64 - 1` range, distinct from `U64`. Its arithmetic uses the checked-arithmetic node. The wire spelling is `usize` for the bare scalar surface, and the active annotation and sum payload spelling is `USize`. It is the index and length type: `slice_len` produces it and `index` requires it.

The fixed-width USize shift increment admits the existing `word_shift` node for nonnegative unsuffixed literal counts 0–63. Both directions operate on 64 bits. Right shifts fill with zeros and left shifts discard the bits above width 64. Word casts, bitwise operations and dynamic word shifts over USize still fail closed.

**C — `for` is a primitive node of a later increment.** Increment 2 introduces `for` (node increment 2); increment 1 admits only the counted `while`. `for` and `loop` sources fail closed with their own diagnostics.

**D — assignment places.** `Assign { place, value }` with `Place { Local { id } | Element { base, index } }`. An element place is admitted only over an exclusive sequence (`MutSequence`) or an own local array; a write through a shared borrow fails closed. Assignment never creates a binding — the place must exist before the statement. Compound assignments (`+=` and siblings) desugar into the plain assignment whose value is the checked arithmetic of the place read and the assigned value — `i += 1` is exactly `i = i + 1` — and the desugar is admitted only when every place operand is a plain value read (a literal or a name), so the re-evaluation of the place is unobservable. `i = 1 + i` is a different identity from `i = i + 1`; the flipped operand order is a different algorithm and hashes differently.

**E — the `for` traversal is a primitive node with the element role derived from the iterator surface (increment 2, owner decision, 2026-12-12).** `For { iterator, pattern, body }`: the iterator is evaluated exactly once before the loop and its position inside the node is identity; each iteration pulls one element, binds it to the pattern, runs the body, and exhaustion ends the loop. The element role follows the iterator's surface: a shared sequence lends a shared element borrow, an exclusive sequence an exclusive element borrow, and an own array or an owned owner transfers ownership of each element (the traversal consumes them). The traversal is not a sum, so exhaustiveness does not apply — the pattern binds the element or discards it. A `for` never exits unconditionally (the structural exit rule of the `while`), unlabeled `break` and `continue` bind to the nearest enclosing loop, and loops stay fail-closed inside closures. Termination is exhaustion; element bounds stay verification obligations.

**F — argument roles are identity at interface calls (increment 2, owner decision, 2026-12-12).** The resolved interface call carries each argument's passing role from the role-compatible table: a plain value pass (an exact type match; owners move), a shared storage view (`Vector<U8>` and friends lend their elements as the shared sequence parameter), or an exclusive owner borrow. The roles ride the call node only when some argument is not a plain value pass (`skip_serializing_if` keeps the all-value encoding byte-identical to the plain value pass), the adapter derives them through the table, and admission re-derives them — a wire call cannot carry a role its shapes do not commit to. The `&mut owner` spelling of a call argument is the borrow marker at that call: the access mode the operation fixes is what carries identity.

**G — the allocation-owner family is closed and byte-owned (increment 2, owner decision, 2026-12-12).** `BodyType::Owner { element, kind, borrow }` with `OwnerKind { Allocation, Vector }` and the borrow modes owned/exclusive/shared; the wire spellings are `Allocation<U8>` and `Vector<U8>` for the owned surface and `&mut {spelling}` for the exclusive owner borrow (the append and push parameter surface). Owner elements must be bytes in this increment — non-byte owner elements fail closed — and the `ByteVec` collapse spelling decodes to the owned `Vector<U8>` exactly like the byte-slice spellings. The shared borrow mode exists only as the derived element surface of a shared traversal and has no parameter spelling. The admitted operations are exactly `values` (fatal-on-failure reservation, typed by its binding context like the `ok`/`err` constructors), `try_values` (optional reservation), `push` (moves a byte into the next slot; the result is the honest `Result<Unit, element>` — a unit ok because the ABI carries no value, and the element err returning ownership to the caller), `pop` (the element as an option), `len` and `capacity` (shared reads), and `into_values` (consumes an owned allocation into the owned vector). The allocation push uses Unit only as a sum payload. The separate standalone whole-block SIMD stores complete with Unit after one verified exclusive store. Unit bindings, parameters and explicit construction fail closed.

### Closed bootstrap byte-window consumers

The named bootstrap source rewrites and validator renderer use the
`consume_byte_window` loop direction with a USize cursor and an
immutable byte limit in the measure. Admission re-derives the
complete named algorithm before accepting this direction. Each
continuing rewrite path advances by one byte, a checked nonempty
operand width, or a checked quoted window. The validator's inner
loop advances to a space delimiter or the end of its literal
shape. Its outer loop advances past that position, using
`length + 1` as the termination bound to account for a terminal
token without a trailing space. No existing loop direction changes meaning.

The validator's ordered match on a shared byte view uses
`byte_string` arm patterns with exact bytes and length and one
final wildcard. It compares a single evaluated view and executes
the first matching arm. The link join copies descriptors from its
immutable local table through a shared traversal. Those
descriptors lend shared byte slices to the pinned scanner and
quoted reader. Its two separately owned names only lend bounded
shared views to the output vector. Verification precedes the one
owned return.

The row projector checks the exact length-field provider before
forming eight ordered ranges from the borrowed frame. The prior
field's end is the next field's start, and an out-of-frame end
rejects before any related field view. Its Linux-scoped dispatch
also requires each scoped callee's exact local binding. This
qualification applies to the closed projector graph; ordinary
direct calls keep the portable-callee rule.

## Nodes and rules

### Types

| Node | Wire spelling | Notes |
|---|---|---|
| `ScalarType::Usize` | `usize` (scalar wire), `USize` (active annotation, sum payload) | 64-bit unsigned, full range. Checked arithmetic and literal shifts. |
| `BorrowRole { Shared, Exclusive }` | `shared`, `exclusive` | the role is identity |
| `BodyType::Sequence { element, role }` | `Sequence<{element}>` / `MutSequence<{element}>` | collapse spellings: `ByteSlice`, `&[U8]` → shared `Sequence<U8>`; `MutSequence`, `BorrowedSlice`, `&mut [U8]` → exclusive `MutSequence<U8>`; the borrow-kind objects `{"type":{"slice":"U8"},"borrow":"shared"/"exclusive"}` collapse the same way |
| `BodyType::Array { element, length }` | `[{element}; {length}]` | exact decimal length, canonical separator `; ` |
| `BodyType::Owner { element, kind, borrow }` | `Allocation<U8>` / `Vector<U8>`; `&mut {spelling}` (exclusive) | the owner surfaces of increment 2; `ByteVec` decodes to the owned `Vector<U8>`; owner elements are bytes only; the shared mode is a derived traversal surface with no parameter spelling |
| `BodyType::Iterator { element, role: Option<BorrowRole> }` | `Iterator<{element}>`, `Iterator<Shared<{element}>>`, `Iterator<Exclusive<{element}>>` | the pull-iterator surfaces of increment 3, exactly the lang.md spellings; the bare surface is the owning iterator `iterator::into_iter` produces, the wrapped ones borrow for the cursor's lifetime; the role is identity; elements are fixed-width scalars other than U128 — generic payloads, compound payloads, floats and owner elements fail closed; the frontend's `MutIterator<T>` parameter-kind spelling stays in the native layer (no collapse form exists — the body surface has no historical iterator spellings) |
| `BodyType::Unit` | `Unit` | the no-value sum payload of the push result and the trap result; never a binding, parameter or result surface |

Sequence and array elements are fixed-width scalar types other than the word-only `U128`; iterator elements are fixed-width scalar types only (no owner elements). Generic payloads, callable markers, sums, floats, records and owners fail closed at every element surface. The element scalarness is enforced at every surface where an element type arises: spelling parse, array-literal inference, and the parameter/binding annotations. All historical scalar, float, sum, record and callable spellings are byte-identical; the sequence spellings are additive; the iterator spellings are new.

### Statements

| Node | Wire | Semantics |
|---|---|---|
| `While { condition, body, measure }` | `while` | the counted or midpoint loop; the measure commits to the endpoints and exact direction; a while never exits unconditionally |
| `Assign { place, value }` | `assign` | the place must exist; the value type must equal the place type; element places over exclusive sequences and own arrays only |
| `Break` | `break` | unlabeled exit of the nearest enclosing loop |
| `Continue` | `continue` | unlabeled next iteration of the nearest enclosing loop |
| `For { iterator, pattern, body }` | `for` | the primitive traversal (decision E): the iterator evaluates exactly once before the loop, each iteration pulls, binds, runs, and exhaustion ends the loop; the element role follows the iterator surface; never exits unconditionally |
| `Loop { body }` | `loop` | the unconditional loop of increment 3: no condition, no measure — termination comes only from a `break` binding to it, and a `loop` is a `break` and `continue` target exactly like the other loops; the divergence rule is structural (see below) |

**Nested loops and boundary crossing.** Nesting is admitted structurally: each loop derives its own measure from its own top-level statements, and the deep scans of an outer loop treat the inner loop's assignments like any other nested assignment. `break` and `continue` bind to the nearest enclosing loop — a `loop` is that nearest loop exactly like a `while` or a `for` — and the language has no labeled loops in this fragment (a label fails closed), so crossing a loop boundary is not expressible. A loop inside a closure fails closed (`loops are not admitted inside closures`), which also means a `break` or `continue` can never cross a closure boundary. An instruction after a `break` or `continue` in the same block fails closed by the existing unconditional-exit rule.

**The `loop` divergence rule.** The unconditional loop diverges exactly when no `break` belonging to it occurs in its body — the structural form of the rustc `!` semantics, where `loop { ... }` without a targeting `break` has the never type. A `break` belongs to the innermost enclosing loop, so a break inside a nested loop binds to that nested loop and does not keep the outer loop diverging; blocks, `if` branches and match arms absorb no break, so a conditionally executed break is still a break of this loop. Admission derives the rule structurally: a loop with a targeting break may complete (statements after it always run, like `while` and `for`), while a loop without one never completes — the statements after it fail closed by the all-paths rule, and a diverging loop is a legal exit path of a branch, which the exits rule counts exactly like a `return`. This keeps admission sound in both directions: it never declares a completing loop unreachable, and it never lets a statement after a truly diverging loop run.

**Value forms in a loop condition.** A value-position `if` or `match` in a loop condition fails closed (`a loop condition cannot contain a value-position if or match`). The temporary scheme hoists a value form's statement before the enclosing statement; before a loop header that hoist would evaluate the form once instead of on every iteration, and the scheme cannot lift across the header. A once-computed condition bound to a local before the loop remains the admitted spelling of that semantics.

### Expressions

| Node | Wire | Typing |
|---|---|---|
| `SliceLen { operand }` | `slice_len` | operand carries a sequence or array type; result `Usize` |
| `Index { base, index }` | `index` | base sequence or array; index `Usize`; result the element type; bounds are a verification obligation, not admission |
| `ArrayLiteral { length, elements }` | `array_literal` | the ordered element list is the evaluation order and is identity; the length equals the element count and at least one element is required; all elements share the inferred element type |
| `RangeSlice { base, start, end? }` | `range_slice` | the view read `x[a..b]` / `x[a..]`; the end bound is optional and omitted from the wire when absent, so the open and the bounded view are byte-distinct identities; the result is the element sequence with the view's role (an array base lends a shared view); bounds are `Usize` and their arithmetic is verification |
| `Values { capacity }` / `TryValues { capacity }` | `allocation_values` / `allocation_try_values` | the reservations type by their binding context like the `ok`/`err` constructors; the produced owner's element and kind come from the annotation |
| `Push { owner, value }` | `allocation_push` | moves the byte into the next slot; the result is `Result<Unit, element>` typed bottom-up through the owner argument |
| `Pop { owner }` | `allocation_pop` | moves the last initialized value out as an option |
| `Len { owner }` / `Capacity { owner }` | `allocation_len` / `allocation_capacity` | the shared reads of the initialized length and the fixed element limit, typed `Usize` |
| `IntoValues { owner }` | `allocation_into_values` | consumes an owned allocation into the owned vector; borrowed owners cannot be consumed |
| `InterfaceCall { reference, signature, arguments, argument_roles? }` | `interface_call` | the same-package qualified call resolved through the candidate's own interface, binding and function rows; body-surface parameters and result; the argument roles ride only when some argument is not a plain value pass (decision F) |
| `FromFn { pull }` | `from_fn` | the `iterator::from_fn` constructor of increment 3: the pull is the zero-argument closure the dialect's from_fn spelling takes, the one admitted typed closure position beyond the discarded statement; the node types by its iterator binding or result context exactly like the `ok`/`err` constructors and the reservations — the element comes from the pull's option payload and is cross-checked against the context, the borrow role is the context's surface; the pull's captured bindings carry the iterator state between steps (the dialect's "each step calls pull exactly once") |
| `IntoIter { operand }` | `into_iter` | the `iterator::into_iter` constructor of increment 3: consumes an owned iterable — an own local array or an owned owner — into the owning iterator over its elements; typed bottom-up from the operand; borrowed iterables fail closed because the fragment cannot state the borrow the cursor would retain |

Byte literals `b'x'` project to the existing `Integer { U8 }` node, exactly like `120u8`; the byte spelling is not identity.

### Normalization

Binding identifiers are assigned in traversal order by syntactic occurrence, never per iteration; the identifier scheme (user half-space and reserved temporary half-space) is unchanged, and loops introduce no temporaries. The `for` pattern binding numbers in traversal order at its loop and stays visible to the body only; the element role derives from the iterator surface at normalization and re-derives at admission, so renaming the element preserves BodyHash while changing the iterator's surface changes it. The `loop` body normalizes like any block: it carries no condition, so no hoist can move a per-iteration computation out, and every value form inside the body hoists within the body and stays per-iteration. `Assign` creates no new bindings: a local place resolves against the current lexical scopes and fails closed when the name is undeclared (`assignment to an undeclared binding`). The counter assignment of a measure references an existing local. The measure derives structurally at normalization (the derivation returns the counter and the bound or fails closed with the precise reason), and validation re-derives it and compares it against the stored measure, so a wire-encoded `while` cannot carry a measure disconnected from its condition and body. The pull closure normalizes like any closure — captures resolve against the enclosing scopes, capture roles carry identity, parameters are empty — and its statements normalize in their own scope layered over the enclosing one.

### Admission (validate_block)

Admission carries a loop depth and a closure flag. `Break` and `Continue` require a nonzero loop depth and mark the block as exiting unconditionally on every path. `While` requires a boolean condition, re-derives the measure, compares it with the stored measure, and validates the body under depth + 1; the loop itself never exits unconditionally, so the statements after it always run. `Loop` validates its body under depth + 1 with no measure derivation — it has no measure — and exits unconditionally exactly when no break belonging to it occurs in its body (the divergence rule above), which is what makes a diverging loop a legal branch exit path. `For` derives the element surface from the iterator and validates the body under depth + 1; a `for` never exits unconditionally, and a `for` over an iterator value fails closed (the pull semantics have no canonical consumption node). `Assign` checks place existence, the element write surface (exclusive role or own array; a write through a shared borrow fails closed), the `Usize` index type and the value type. Element bounds are not admission: they are verification obligations for the proof backends, like the other numeric premises.

The closure flag fails closed on every loop (`loops are not admitted inside closures`) before any measure derivation runs, both on the wire path and — through an authored-shape scan — during normalization. A `from_fn` constructor fails closed inside any closure with its own diagnostic (`a from_fn constructor is not admitted inside a closure`): a closure-nested iterator is a constructor shape whose consumption semantics — what pulling an enclosing pull does to the nested iterator's retained state — have no defined story in this fragment, and no admitted node consumes an iterator yet. The `from_fn` node types by its iterator binding or result context: a context that is not an `Iterator` surface, a pull that is not a closure, a pull with a parameter, a pull that does not return an option, and a pull payload that mismatches the context element each fail closed with the precise reason. The borrow role of the produced iterator is the context's surface and is deliberately not re-derived from the pull's captures: which borrowed surface a pull's state retains is a lifetime property the capture roles cannot state (a shared cursor's pull captures both a shared sequence and an exclusive mutable index), and inventing a derivation would freeze a heuristic into identity. The `into_iter` node types bottom-up and admits only owned iterables.

### Wire and identity

All new nodes ride the v1 envelope unchanged: additive `kind` variants under the strict codec, no field of any historical node changed, no new top-level body kind. The measure fields serialize inside the `while` node and therefore enter BodyHash; the wire round-trip is byte-exact, and the strict codec rejects unknown spellings, noncanonical integers and a tampered measure. Historical vectors stay byte-for-byte identical because every addition is a new variant or a new wire spelling that no historical encoding used.

```mermaid
flowchart TD
    subgraph source["Stored source body (syn)"]
        S["while / for / loop / let mut / x = y / x += 1<br/>x&#91;i&#93; / x&#91;a..b&#93; / slice::len / b'x' / &#91;0u8; 20&#93;<br/>allocation::values|push|len|capacity|into_values<br/>iterator::from_fn(pull) / iterator::into_iter(value)<br/>stdlib::append_bytes(...) / builtin::trap() / !0usize"]
    end
    subgraph adapter["callable-source adapter (server)"]
        A1["lowering + fail-closed map<br/>(labels, plain match, unsafe,<br/>deref/field writes, shared writes,<br/>iterator consumption, non-byte owners,<br/>generic pulls, nested from_fn)"]
        A2["AuthoredStatement / AuthoredExpression<br/>(While, For, Loop, Assign, Index, RangeSlice,<br/>allocation ops, FromFn{pull}, IntoIter,<br/>InterfaceCall, SliceLen, ArrayLiteral,<br/>literals, if-let over sums)"]
    end
    subgraph ast["Canonical AST (library)"]
        N1["normalize: ids in traversal order,<br/>+= desugar, measure derivation,<br/>for element role derivation,<br/>pull closure capture resolution"]
        N2["Statement: While{measure} / For{pattern}<br/>/ Loop{body} / Assign{place} / Break / Continue"]
        N3["Expression: SliceLen / Index / RangeSlice /<br/>allocation ops / FromFn{pull} / IntoIter /<br/>InterfaceCall{roles} / ArrayLiteral"]
    end
    subgraph admission["Admission"]
        V1["validate_block: loop depth, closure flag,<br/>place surfaces, Usize index, types,<br/>for element surfaces, argument roles,<br/>owner access rules, from_fn context typing,<br/>structural loop divergence"]
        V2["measure and role re-derivation<br/>(wire tamper fails closed)"]
        V3["typed codec: byte-exact round-trip,<br/>strict spellings (Iterator<...> additive)"]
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

The proof-IR float fragment and its verification lowering are untouched in these increments: the float reader keeps failing closed on every loop form and on the iterator constructors, and the loop bounds and element bounds become proof obligations only when the loop family reaches the verification integration increments.

## Source projection (callable-source adapter)

The callable-source adapter extends the admitted fragment with the loop forms and keeps everything else fail closed with precise diagnostics. Unsuffixed integer literals adapt to the surrounding fixed-width integer context (the other comparison operand, the declared binding annotation, the assignment place type, the `Usize` index) exactly like the dialect's scalar lowering, so the published bodies (`capacity < 20`, `let mut index: Usize = 0`) project verbatim. The sum constructors take their dedicated integer forms (`some_integer`, `option_none`) for integer payloads and the general `some`/`none` nodes for everything else. `slice::len(x)` is the only admitted element-count qualified call; the `iterator::from_fn` and `iterator::into_iter` constructors intercept the exact two-segment qualified spellings before interface resolution — every other iterator operation (`next` and siblings) keeps failing closed as an unresolved interface call. The pull lowers as the one admitted typed closure position beyond the discarded statement: the pull requires the `-> Option<...>` result annotation, its body types against its own result (so `return None` and the tail `None` type correctly inside the pull), and the `move` spelling captures the state by owned transfer exactly like any closure. Exact record parameters resolve through the candidate package's own structure rows, mirroring the direct-call resolution.

Increment-1 fixture coverage stays: the stdlib `first_byte` body (the traversal template: counted while, indexed needle comparison, plain `i = i + 1` increment) and the decimal digit writer (two counted loops, `first += 1` desugaring, element writes into the exclusive `&mut [U8]` parameter, record field reads, the `[...]` array literal) project from their stored `canonicalBody` strings and evaluate against independent references through the loop-aware estimators; the increment-2 `append_bytes` and `join` bodies project verbatim through the owner-aware estimators.

Increment-3 fixture coverage: the counted spin loop (`loop` with its structural break, statements after the loop running), the diverging tail loop as the body's exit path, the monomorphic shared-cursor body (`let mut index: Usize = 0; iterator::from_fn(|| -> Option<U8> { ... })` in the return position — the pull captures the exclusive index state and the shared sequence, and the pull-step harness evaluates a limited number of steps against an independent reference: elements in order, `None` after exhaustion, repeated `None` with no state change), and the `into_iter` consumption of an owned array all project from source and evaluate through the loop-aware estimators.

The published stdlib `from_fn` bodies stay outside this projection, and the boundary is honest: every one of them is generic over the element type (generic bodies fail closed), yields borrowed elements through `&value[index]` and segment views through `&value[start..end]` (no element-reference surfaces — a pull that yields a borrowed element cannot be stated without loss and fails closed at the reference rule), and the exclusive cursors compose `option::take` and `slice::split_first_mut`, which have no admitted spellings. The monomorphic shared-cursor fixture above is the honest analog: same pull shape, owned scalar reads, no generic parameters.

### Fail-closed map

Every rejection carries a precise diagnostic; the map below is the cumulative contract of the implemented increments.

| Rejected form | Diagnostic |
|---|---|
| generic callable bodies | `generic callable bodies are outside this projection` |
| `for` over an iterator value (`for x in from_fn(...)`) | `a for iterator must be a sequence, an own array or an owned owner` |
| `for` over a range object | `a range view requires a base operand` |
| `iterator::next` and every other iterator operation | `resolved interface iterator.next is outside the candidate package` (no admitted spelling exists; pull semantics are reached only through `from_fn`) |
| generic `Iterator<T>` / `Iterator<Shared<T>>` spellings | `iterator elements must be fixed-width scalar types` |
| compound, float, owner and U128 iterator elements | `iterator elements must be fixed-width scalar types` |
| `from_fn` with zero or several arguments | `iterator::from_fn takes exactly one pull argument` |
| `from_fn` without an iterator binding or result context | `from_fn requires an iterator binding or result context` |
| `from_fn` pull that is not a closure | `the from_fn pull must be a closure` |
| pull with a parameter; pull without the option result annotation | `the from_fn pull must be a zero-argument closure` / `the from_fn pull requires an option result annotation` |
| pull that does not return an option; pull payload mismatching the context element | `the from_fn pull must return the element as an option` / `the from_fn pull payload does not match the iterator element` |
| `from_fn` constructor inside any closure (a pull-nested one included) | `a from_fn constructor is not admitted inside a closure` |
| pull that yields a borrowed element (`&value[index]`) | `references outside range views are outside this projection` |
| `into_iter` over a borrowed sequence or a non-iterable | `into_iter consumes an owned iterable; a borrowed sequence is outside this projection` / `into_iter requires an owned array or owner operand` |
| `slice::split_first_mut` / `option::take` | no admitted spellings: they fail closed as unresolved or generic interface calls (`resolved interface ... is outside the candidate package` / `generic or compound sequence payloads fail closed`) |
| constructor `for` patterns | `a for pattern binds the element or discards it` |
| iterating a borrowed owner | `iterating a borrowed owner is outside this projection` |
| non-byte owner elements | `owner elements must be bytes in this increment` |
| shared owner-borrow parameters | `unsupported body type` (the shared mode has no parameter spelling) |
| allocation operations beyond the closed list (`prefix`, `reserve`, `bytes_mut`, `try_bytes`, general `into_utf8`) | `allocation::<op> is outside this increment; the admitted operations are values, try_values, push, pop, len, capacity and into_values` |
| reservations without an owner binding context | `values requires an owned owner binding annotation` / `try_values requires an optional owner binding annotation` |
| unit bindings, parameters and results; `ok` over a unit payload | `the unit surface carries no value and is not admitted as a binding type` / `ok cannot construct a unit payload; only push produces one` |
| inclusive range bounds; mutable range views | `inclusive range bounds are outside this projection` / `a mutable reference is outside this projection` |
| value forms in range bounds | `a range bound cannot contain a value-position if or match` |
| labeled loops / labeled or valued `break` | `labeled loops are outside this projection` / `labeled or valued breaks are outside this projection` |
| match statements (constant-variant and or-pattern matches) | `match statements are outside this projection (constant-variant and or-pattern matches are a later increment)` |
| range slices (`&x[a..b]`) | `range slices are outside this projection` |
| qualified calls other than `slice::len` and the two iterator constructors (allocation, `builtin::trap` excepted) | `resolved interface calls are outside this projection (slice::len is the only admitted qualified form)` |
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
| `break`/`continue` outside a loop; instruction after them or after a diverging `loop` | `break and continue require an enclosing loop` / `statement after unconditional exit in scalar subset` |
| `unsafe` blocks, atomics | `unsafe blocks are outside this projection` |
| generic or non-scalar sequence/array payloads, word-only `U128` elements | `sequence and array elements must be fixed-width scalar types` (and the word-only U128 rule) |

## Increments

1. **Increment 1 (implemented).** Counted `while` with the measure field in identity; `Assign` with local and element places; `Break`/`Continue`; `SliceLen`, `Index`, `ArrayLiteral`; `Usize`; the sequence and array body surfaces with the collapse spellings; the callable-source adapter forms; byte-exact vectors; the loop-aware estimators.
2. **Increment 2 (implemented, owner decision, 2026-12-12).** The `for` primitive node with the derived element role (decision E); the range view read; the borrowed-argument roles of interface calls with the role-compatible table (decision F); the closed allocation-owner family with its seven operations and the unit payload (decision G); the trap boundary as a registered primitive call in discard positions; the byte-owner sequence elements; the published `append_bytes` and `join` fixtures with the owner-aware estimators; byte-exact vectors.
3. **Increment 3 (implemented).** The unconditional `Loop` node with the structural rustc `!` divergence rule and `loop` as a `break`/`continue` target; the `Iterator` body surfaces (`Iterator<{element}>`, `Iterator<Shared<{element}>>`, `Iterator<Exclusive<{element}>>`) with scalar-only elements; the `FromFn` constructor whose pull is the zero-argument closure — the one admitted typed closure position beyond the discarded statement — typed by its iterator binding or result context with the pull payload cross-checked against the context element; the `IntoIter` consumption of owned iterables typed bottom-up; the source-adapter interception of the exact `iterator::from_fn`/`iterator::into_iter` spellings; the pull-step estimator harness with the limited unroll; byte-exact vectors. The boundary: the published stdlib `from_fn` bodies stay fail closed — they are generic over the element type, yield borrowed elements and segment views, and compose `option::take`/`slice::split_first_mut`, none of which the fragment states; the monomorphic shared-cursor fixture is the honest analog.
4. **Increment 4 (not implemented).** Allocation operations beyond the closed list (`prefix`, `reserve`, `bytes_mut`, `try_bytes`, general `into_utf8`) and non-byte owner elements; the remaining control forms (match statements over sequence shapes) with their ownership and cleanup semantics; iterator consumption (a `next` surface and `for` over an iterator value) with the pull-state semantics that unlocks; the proof-lowering integration for termination and element bounds.

The synchronous Linux x86-64 `(U64) -> Text` decimal composition admits
the shipped `stdlib.to_string` body. Its typed projection checks the
20-byte initialized buffer, the exclusive loan to the exact decimal
writer and the shared view of the returned suffix. The reservation
equals the length of that view. The exact bounded append must copy the
view in order and release the exclusive allocation loan before
`allocation::into_utf8` consumes the owner. The conversion validates
the initialized prefix and returns the same backing allocation on
failure. This composition returns the successful text and preserves
the exact registered `builtin.trap` requirement on both failure paths.
The Protobuf row stores formatted source from the named AST and its
typed reference context. The separate name-independent projection
commits to operations, loan roles, order and semantic references.
The sibling text forms admit the shipped Linux x86-64 `to_owned`,
`push_str` and `push_char` compositions. `Utf8` is a shared UTF-8
borrow and `&mut Text` is an exclusive loan of the owning value. The
copy allocates space for the entire borrowed view. String append takes
the backing allocation from the exclusive target and reserves room for
the suffix while retaining the initialized prefix. Both operations
check the exact ordered byte append and end its loan before moving the
allocation into the existing checked UTF-8 conversion. The failure
arms use the exact registered trap. The exclusive form writes the
successful owner back to its target. Scalar append lends a local
four-byte buffer to the existing UTF-8 encoder, passes the complete
borrow to the exact `push_str` provider and ends the loan before the
buffer leaves scope. The caller cannot use its exclusive target as the
simultaneous shared suffix. The named-text record preserves the written
names and retained references. BodyHash uses the separate typed
projection. The standalone Linux x86-64 form accepts an owned
`Allocation<U8>` and returns the complete `Result<Text, Allocation<U8>>`.
It carries one live value through named aliases, the consuming
conversion and return. An exhaustive match can forward each payload
through its original variant. The checker refuses reused owners,
discarded outcomes and overlapping loan expressions in this fragment.
The existing hosted conversion validates the initialized prefix and
transfers the same backing allocation to either outcome. General
resource-control flow and non-byte allocations remain outside this
standalone path.

## Limitations and unresolved questions

- **Mutability on the wire.** The canonical `Let` carries no mutability field (the declared mutability is a source-level capture-role input, never identity by itself), so the wire cannot distinguish an assignment to a declared-mutable local from one to an immutable local; the source adapter enforces the mutable-slot rule, and the wire enforces place existence and the element write surface. A later increment that needs wire-level mutability must add it as identity, which changes BodyHash.
- **Measure redundancy.** The measure is derivable from the condition and the body, so it never changes identity independently; its role is to be explicit on the wire and to give the verifier the termination premise directly. The re-derivation comparison is the tamper gate.
- **Element bounds.** `Index` and element writes do not check bounds at admission. Until the verification increments, a bounds violation is a runtime failure of the admitted program, exactly as in the source language; the proof backends receive the obligation, not an admission gate.
- **Estimator budgets.** The test estimators unroll loops under a fixed budget (4096 iterations). Admission guarantees termination, so the budget is a harness runaway bound, not a semantics boundary. The pull-step harness evaluates a limited number of steps of a `from_fn` pull — a fixture-level evaluation of the dialect's pull semantics ("each step calls pull exactly once"), because no canonical node consumes an iterator yet.
- **The iterator borrow role is the context's surface.** `from_fn` cross-checks the pull's option payload against the context element, but the borrow role of the produced iterator is not re-derived from the pull's captures: which borrowed surface the pull's state retains is a lifetime property the capture roles cannot state (a shared cursor's pull captures both a shared sequence and an exclusive mutable index). A wire body cannot carry a role its pull contradicts today only because the role rides the annotation; the re-derivation story belongs to the consumption increment.
- **No iterator consumption exists.** `next()` has no admitted spelling (a qualified `iterator::next` call fails closed as an unresolved interface call) and `for` over an iterator value fails closed, so an iterator value is constructed and carried but never consumed inside the fragment. Every iterator is therefore an inert constructor shape in execution terms; the consumption increment must define what pulling does to the retained state before any consumption form is admitted, and `from_fn` constructors stay banned inside closures until then.
- **Affinity is admission-loose.** The canonical surface knows an owner is consumed by `into_values` and by a `for` traversal, and an owned iterable by `into_iter`, but the use-after-move check stays a production admission obligation like the borrow-lifetime rule: the wire cannot reject a second use of a moved value until the checker lands.
- **The trap boundary does not exit admission.** A discarded trap marks no unconditional exit: statements after it and branches ending in it stay fall-through shapes in admission, which accepts unreachable code after a trap but rejects nothing sound; the divergence premise joins the verification records with the trap contract reference.
- **The unit payload is producer-locked.** `Result<Unit, element>` has exactly one producer (the push operation) and one consumer shape (the `if let Err` rejection); the `ok` constructor rejects it and the pattern binds wildcards only, so the no-value payload cannot fabricate a value.
- **Constant spellings.** The `!0<usize type>` maximum-constant spelling projects to the canonical literal at the adapter; no other constant arithmetic folds, and every other bitwise-negation form fails closed.
- **Unresolved.** Whether `slice_len` should also admit borrowed iterators, whether the iterator's borrow role should ever re-derive from the pull's captures once consumption exists, whether the nested-`from_fn` ban lifts with a defined pull-state story, which further directions to admit beyond the counted and midpoint forms, whether the shared owner-borrow mode should ever gain a parameter spelling, and how the element-bound premises compose with the contract language are left to the increments that introduce those forms.
