# ADR-087 — Typed exit projections and pure result matching in function contracts

- **Status** — Accepted on 2026-12-28. Implementation and edition allocation remain open.
- **Scope** — Predicates over completed synchronous calls
- **Review** — Independent review approved the revised language design at `f1e5c9b2c6afdfcfe5179284fd99cf05c66a59b1` on 2026-12-28 UTC.

## Problem

[Scalar predicates](037-scalar-contract-language.md) constrain the returned
value. [Conditional effects](091-conditional-function-effects.md) bound
accesses and preserve storage outside the write set. Neither gives a general
expression for the final value of an element inside that set. The existing
`append_initialized_byte` predicate supplies such an equality for one operation.
Contracts also need to distinguish returned constructors without turning a
returned `Err` into a language error.

## Decision

Keep existing scalar operators, mathematical arithmetic, type checks and
boundary ranges. Resolve every expression against the exact signature at
each use. Recognize projection names in call position. This decision defines
no new table, wire tag, error label or permission.

### Slice observations

`len(s)` is the immutable entry extent of a named synchronous borrowed slice,
including in `requires` and `ensures`. It observes no element. Initially admit
only initialized `&[U8]` and `&mut [U8]` with fixed extent in the closed
memory domain of ADR-091. Keep its provenance, disjointness, loan and
ownership requirements. An empty slice still needs a valid binding.

`post_at(s, i)` denotes the element at mathematical integer index `i` in
the completed value exit, before the synchronous loan ends. Resolve `s` to
its entry binding. Compute `i` from pure entry terms and the permitted
result, independently of exit memory. Use a typed indexed observation in
the verification IR with state `Entry | Exit`, binding, index and resolved
element type. Only `Exit` has this surface form. Reserve entry element
projection and other element types for separate decisions. A `U8` observation
embeds in mathematical integers with range 0 through 255.

On every path demanding the element, prove the binding still denotes live
storage, `0 <= i < len(s)`, representable address calculations and definite
initialization at exit. Establish these independently of the observed value.
A logical observation performs no program access, creates no permission and
discharges no source read or write obligation. Never supply a default value
for an undefined observation.

Type-check both operands even on unreachable paths. Demand the left operand
of `and` and `or` first. Demand the right operand only when the left is true
for `and` or false for `or`. Other operators demand their operands, with
comparison chains expanded in source order into adjacent comparisons joined
by `and`. Preserve order and demand conditions through normalization and
lowering. Separate rules have no evaluation order.

### Pure result matching

Use the existing constructor patterns in a pure expression. For example,
the following condition bounds a returned index. Establishing that it is the
first occurrence requires additional evidence.

```text
ensures match result { Some(i) => i < len(bytes), None => True }
```

Initially allow `match result { pattern => expression, pattern => expression }`
in value postconditions and value effect guards. Require exactly one arm per
constructor, `Some(x)` and `None` for `Option<T>` or `Ok(x)` and `Err(e)` for
`Result<T,E>`, in either order. A payload pattern is a fresh identifier or
`_`. Reject missing, duplicate, overlapping or mismatched constructors.
A binding has its constructor's exact payload type and exists only inside
that arm. Check all arms against one common result sort. Demand only the
selected arm. Initially allow Boolean and integer arm results and scalar
payload bindings. Use `_` for unit or opaque payloads only when their exact
typed domains and validity are established independently. Otherwise report
`UNSUPPORTED`. No nested matches, moves, calls, cleanup or resource acquisition
occur in these expressions.

`Some`, `None`, `Ok` and `Err` are values. For example,
`match result { Ok(_) => True, Err(_) => False }` selects a value case.
Only a separately declared language error has an error label and no result.
A constructor scan of a body cannot determine the contract's outcome domain.

## Separate outcomes from exit constraints

1. Classify each `ensures` before simplification. A clause without an exit
   observation is a pure value constraint. Initially accept an exit clause
   only as `post_at(s, i) == v` or `g or post_at(s, i) == v` with pure
   Boolean `g` and pure integer `v`. Every use of `post_at` requires explicit
   `outcome_effect` rules, even if a guard makes the observation unreachable.
   Reject exit observations in entry rules, error guards, effect guards and
   bounds. Report other mixed forms as `UNSUPPORTED` without dropping or
   reordering operands.
2. Build `P` from typed entry validity and preconditions. Build `A` from
   pure value postconditions over entry and typed result, or the conjoined
   guards of the selected declared error. Include all permitted constructor
   payloads. Keep entire exit clauses and effect guards outside `A`.
   Preserve unguarded errors and overlap diagnostics. Prove that `P` is
   inhabited and every entry satisfying `P` admits some `A`.
3. If any `outcome_effect` rule is present, require exactly one matching
   block for each entry and outcome satisfying `P` and `A`. Otherwise skip
   block coverage. A pure `match` postcondition still constrains the result
   and adds no frame guarantee. An explicit block with no clauses has empty
   read and write sets.
4. For each permitted pair prove definedness on demanded paths and existence
   of **at least one common exit state** satisfying all applicable equalities,
   frame, initialization, type and resource constraints together. Multiple
   states may qualify. Separate witnesses for individual constraints do not
   suffice. If a pair has no such state, reject the contract even when another
   result or error remains possible.
5. At a call, establish entry rights for every possible branch before relying
   on return facts. Verify each feasible source trace and its actual exit.
   Check every access, including a write later restored. Clients reason over
   all permitted exits. Refinement must preserve the required inputs, access
   bounds and guarantees. Unresolved obligations cannot establish conformance.

## Worked example and equivalence criterion

For `(dst: &mut [U8], prefix: USize, byte: U8) -> USize` use

```text
ensures (prefix >= len(dst) or result == prefix + 1)
ensures (prefix < len(dst) or result == prefix)
ensures (prefix >= len(dst) or post_at(dst, prefix) == byte)

outcome_effect value when prefix < len(dst) {
    writes dst[prefix..prefix + 1)
    initializes dst[prefix..prefix + 1)
}
outcome_effect value when prefix >= len(dst) {}
```

Let `p` be the entry prefix, `n` the entry extent and `D` the initialized
entry sequence. Prove both implications between these exit guarantees and
the [existing relation](../src/server/sequence_proof.rs) on the full domain.

| Condition | Result | Exit sequence |
| --- | --- | --- |
| `p < n` | `p + 1` | `D` with only element `p` replaced by `byte` |
| `p >= n` | `p` | `D` |

In the first case the endpoint fits because `p + 1 <= n`. The equality fixes
the selected element and the frame preserves every other element. In the
second case the frame is empty of writes and no element or increment is
demanded. Include empty storage, one byte, exact end, oversized prefixes
and maximum `USize`. Adding `requires prefix <= len(dst)` would lose inputs.
Prove physical address representability, entry permissions and actual access
traces separately from the sequence equations. A byte may already equal
the requested value. Neither equality nor `writes` proves an actual store.

## Identity, review and adoption

Preserve existing predicate spelling in rule identity and the existing
function contract envelope with kind, null state signature, edition, registry
digest and sorted distinct rule hashes. Preserve ordered operands and arms.
Use deterministic typed IR with resolved binding identities, observation
state, constructor, scoped payload type and demand conditions. Bind the exact
signature and semantic versions to proof evidence. Never reinterpret existing
bytes or reuse a proof across changed premises.

[ADR-038](038-composite-language-version.md) fixes the meaning of each
component revision. The [language definitions](../src/library/language_version.rs)
include `2.5.8.1.1` for callable effects and `2.5.9.1.1` for exact layouts.
The isolated `2.5.8.2.1` fixture changes only effects for ADR-091 tests.
It does not define these expressions.

| Component in registry order | Existing or test revision | Allocation for a future combined definition |
| --- | --- | --- |
| `syntax` | 2 | Allocate a fresh revision for projection and match grammar. |
| `core_semantics` | 5 | Allocate a fresh revision for conditional definedness and arm selection. |
| `type_system` | 8 and 9 | Allocate a fresh revision distinct from both for element typing and scoped payloads. Specify inherited layout rules explicitly. |
| `effects_execution` | 1, with 2 used only by the fixture | Allocate a fresh revision distinct from both for conditional effects and exit observations together. |
| `modules_packages` | 1 | Retain revision 1 while module and package semantics remain unchanged. |

Allocation of the four immutable revisions remains open. Before activating
an edition, specify which layout rules it inherits, review the exact
combination and adopt the definition. This decision assigns no numbers,
registers no edition and changes no existing admission decision.

Require independent implementation review and all existing edition
checks before enabling these forms. Keep `append_initialized_byte` until
bidirectional equivalence, source traces, caller and refinement checks and
migration of affected identities and references have been verified in that
edition. Keep existing refusals for unsupported cases.

## Acceptance tests

- Check the worked example and a different function with renamed and reordered
  parameters. Reject a wrong slot, wrong value, overrun, unauthorized read,
  uninitialized observation and write followed by restoration outside the frame.
- Check a pure `match` without effects and verify that it adds no frame.
  Reject `post_at` without explicit effects. With effects, reject missing
  or overlapping blocks for a permitted outcome.
- In the worked example, replace the exit clause with
  `prefix >= len(dst) or post_at(dst, prefix + 1) == byte`. This form fits
  the grammar. At the last valid prefix of a nonempty slice, the demanded
  index equals the length. Reject the undefined observation.
- Report `post_at(dst, prefix) == byte or prefix >= len(dst)` as
  `UNSUPPORTED` at the language boundary. Only a lower-level definedness
  check should construct the reversed expression directly. On an empty
  slice its left operand demands an undefined element before the guard.
- For a writable initialized one-byte slice and a `USize` return, use
  `ensures result <= 1` and `outcome_effect value when True { writes dst[0..1) }`.
  Add two separate rules, `ensures result != 1 or post_at(dst, 0) == 0`
  and `ensures result != 1 or post_at(dst, 0) == 1`. Each is feasible alone.
  Reject the combined contract because result 1 has no common exit.
  Result 0 still allows multiple exit bytes.
- Exercise both constructors of each sum and a returned `Err` alongside an
  independent language error. Preserve overlapping language errors. Reject
  out-of-scope bindings, swapped payload types and ill-typed unreachable
  arms. Keep unmodeled nominal payload semantics unsupported.
- Round-trip the new expressions and verify identity changes for changed
  operands, guards or constructors. Replay old byte and hash vectors and
  confirm that existing editions still reject the new expressions.
