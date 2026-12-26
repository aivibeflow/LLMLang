# Generic sum providers and edition coverage

Parent `7eb232ea48c9fce79f72c7ae1eff6f0462b77b8d`. AG-2, AG-3 and U147
remain open. The [live catalog](implementation-073-075-live-named.md)
and historical U018 exclusions retain their own denominators.

## Ordinary declaration path

The [ADR-046 examples](../adr/046-generic-user-functions.md) include
`<T>(value: Option<T>, fallback: T) -> T` and `<T>() -> Option<T>`.
All eleven declarations in the [HTTP driver](../../tools/bootstrap/check_parametric_sums.py)
were rejected by the parent at apply. The new path checks the abstract
declaration in an ordinary user package without granting access to runtime
primitives. It needs no new AST tag, wire version or intrinsic. The earlier
stdlib Result-to-Option projection retains its existing reader.

[Named projection](../src/library/named_function_text/parametric_sum.rs)
requires a synchronous by-value signature over one or two declared variables,
at least one sum, and only bare variables, Option of either variable or
Result of both variables in declaration order. A tail returns one live
slot, constructs a sum, or matches a slot once. The match consumes that
slot. Each constructor payload is local to its own arm. Err can discard
its payload. The result type determines the required payload, without
borrowing, copying or assuming operations on an abstract type.

The [server reader](../src/server/callable_source.rs) lowers the printed
block independently. [Admission and build](../src/server/structural_result.rs)
require equality with the normalized tree and the exact empty contract.
Cold restore reprojects the canonical text, including its signature
context. The implementation preserves identifiers in storage. It assigns
slot IDs and type variable positions only in the semantic projection.
The compiler consumes the checked block via the structural return route.

| Ordinary conformance evidence | Result |
| --- | --- |
| File, original names, cold Linux x86-64 O0 | 11 bindings, version `d119266883db158ff0e806ca03e1532a7ca6663c3633de5f3fef3b850933f083` |
| SQLite, renamed locals and one renamed signature binder, cold Linux x86-64 O3 | 11 bindings, version `0d8f50c2cdf91d517b0d5aa2f42deb725ae01d2936b85e1cce56aff0c63270f5` |
| Explicit independent trees, signature, BodyHash and ImplHash checks against decoded Protobuf | 11 matching BodyHashes across publications. Only the changed signature changes ImplHash. One binding explicitly selects Linux x86-64 |
| Generic operations | Empty and present, successful and failed Result, extracting an error, two Option fallbacks, two Result success fallbacks, error fallback and Option-to-Result |
| Rejections per store | 14 malformed bodies, four wrong signatures, wrong target binding, stronger postcondition, conflicting spelling under an existing key and stale build selection |
| Native observations per build | 70 integer comparisons covering both branches and extreme values, plus six non-Copy tokens with destructor checks |

The packages contain no calls or imports. Verification accepts the structural
checks and emits zero proof certificates. These empty contracts make no
behavioral claim. Native status is unchecked. The independent Rust clients
supply explicit arguments to the emitted exports. The separate existing
parent specialization test exercises two explicit LLMLang record instances
with different exact calls, contract checks and refused substitutions.
The [follow-up caller checks](implementation-073-075-sum-calls.md) cover
closed LLMLang specializations separately. A call with missing arguments and one with a placeholder both fail
in the restricted grammar. Neither is evidence of successful call resolution.
The two new publications are separate probes outside the 274/262 selection.

## What the corpus measures

The [vocabulary inventory](implementation-073-075-ast-vocabulary.json)
counts wire spellings in four tagged v1 enums. There are 74 expression,
14 statement, two place and eight pattern variants. Six tag spellings
overlap, leaving 92 unique spellings. Each hit is counted once per
distinct tree per group. Tags also occur in specialized payloads. A tag
hit alone cannot establish its syntactic position, source availability,
type combinations, target applicability or proof. The edition has no
finite count of all compositions. The ten rows below use the required
[AST families](../adr/implementation-073-075-ast.md) as a second denominator.
They identify outstanding work even for frequently observed tags.

The historical comparison yielded 679 distinct matching preimages
and 79 tags. The 274 active trees had 74 tags, adding only
`allocation_try_values` to that vocabulary. They share 107 BodyHashes.
The 11 new vectors use eight already observed tags. They exercise new
typed compositions and authoring routes without expanding the vocabulary.

These 12 tags were absent from the union. Absence measures only the
named corpora and comparison preimages. Alternate profiles, focused
tests and specialized encodings can exercise the same behavior.

| Missing spellings | Next check |
| --- | --- |
| `allocation_pop`, `from_fn`, `into_iter` | Exercise ownership, cursor consumption, element moves and cleanup on all exits |
| `await`, `closure` | Join existing effect tests to exact captures, lifetimes, suspension and call contexts |
| `method_call` | Legacy comparison and refusal under ADR-054. Preserve historical behavior and hashes. Reject dot and bound-method calls in the adopting edition |
| `try`, `fail` | Distinguish explicit sum propagation from the checked scalar error channel and specialized loop encodings |
| `f80_to_integer`, `float_negate`, `simd_add_sat` | Check exact conversion, rounding, sign bits, lane type and target on the supported native paths |
| `u128` | Keep comparison-only or retired forms out of ordinary admission. Absence does not authorize old arithmetic |

This inventory covers the common v1 enums. It cannot enumerate all
specialized wire families, operators, type combinations or future
extensions from a corpus of examples.

| Family | Scope and gaps beyond these observations |
| --- | --- |
| Literals and constants | Existing scalar, size and floating vectors remain applicable. Arbitrary typed constant references, declaration expressions and nested literal combinations need full reader and printer coverage |
| Locals and parameters | New abstract by-value slots and separate arm scopes. General destructuring, nested shadowing, lifetime and capture combinations need independent round trips |
| Arithmetic and conversion | Retain reviewed widths, rounding, conversion and refusal paths. Unconstrained type variables acquire no arithmetic or comparison. Unsupported widths and pending instruction results remain closed |
| Aggregates, fields and indexing | Existing exact parent and field checks cover selected records. General struct template declaration and instantiation still need a policy. Nested sum and collection compositions need reader and lowering work |
| Control | Two exhaustive unguarded arm forms. Guarded or nested value matches, arbitrary patterns, mixed early exits and propagation across generic branches need ordinary admission and proof |
| Calls | Selected record specializations remain exact. Implement general ordered generic substitutions, exact direct and interface calls, callable contexts and recursive group checks before admitting broader clients |
| Ownership | One consumed scrutinee and one moved result per arm. General borrowed payloads, resource transfer, cleanup ordering across joins and escaping loans remain outside this evidence |
| Effects | No implicit async, unsafe or suspension. Existing scoped futures and static construction do not decide arbitrary future providers, results and captures or mutable static observations. Atomic and interference obligations remain separate |
| Foreign | Ten historical declarations are separate from executable coverage. Retain exact ABI and provider selection. File read_exact still requires all-return confinement, release and isolation |
| Proof and lifecycle | No invented generic postconditions. General quantified proofs, declaration dependencies and verified-to-compiled correspondence remain open |

## Reproduction

Use the conformance server and default binary built from the same source.
Run the [live catalog procedure](implementation-073-075-live-named.md#reproduction)
with `--preimages "$out/active.jsonl"` and the corresponding state store.
For historical diagnostics only, use a disposable source copy. Immediately
after encoding in `semantic_identity::body_hash`, print each canonical JSON
byte string on its own line with a PREIMAGE prefix. Run the unchanged
historical classification test with output capture disabled. The inventory
recomputes the domain-separated hash and joins only matching EQUIVALENT
rows from the committed snapshot. No diagnostic build supplies acceptance
or native evidence.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B tools/bootstrap/check_parametric_sums.py "$server"
python3 -B draft/build/server/tests/unified_parent_specialization.py "$server"
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- parametric_sum
sed -n 's/^PREIMAGE //p' "$out/diagnostic.log" > "$out/historical.jsonl"
python3 -B tools/bootstrap/check_ast_vocabulary.py "$out/historical.jsonl" "$out/active.jsonl"
```

## Remaining gates

Implementation `37fbfdad8872c2c1aad7a90813c52df3c47ba8fa`. Four library
tests and 27 distinct server tests passed, including the guarded floating
solver test run separately. All 94 tooling tests passed. The historical
classifier still reports 679 matching comparisons, five refusals and ten
declarations. Named writers and default admission controls passed on both
stores. The default reader returned the same 274 canonical bodies from
the 13 File and SQLite publications and matched the 262 selected bindings
against prior conformance build inputs. This reopens prior publications
without claiming fresh catalog builds. The existing MemoryReader proof,
execution and Linux refusal driver and the parent specialization, record
mutation, record call and nested cleanup drivers passed. The runtime and
registry receipt still match. No hardware outcome changed.

The final diagnostic-only refinement gives a wrong generic sum signature
its own message. The library, both generic publications, explicit parent
specializations and adoption controls were exercised after this change.
The catalog replay and historical classifier preceded it.

The owner decisions on the five historical defects, five proposed scalar
syscalls, external loan authority and hardware assumptions remain separate.
No approval is recorded here. Complete the remaining edition implementation,
migration and independent replay before enabling default authoring. The
final cold matrix, native Darwin execution and production switch are deferred.
