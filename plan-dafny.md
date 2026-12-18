# LLMLang implementation plan for sequential verification parity with Dafny

**Architecture boundary:** [ADR-082](draft/adr/082-native-verification-ir-and-vcg.md) requires the eventual default parity route to use native typed VIR and VCG, not Dafny or Boogie as a mandatory dependency. Existing Boogie verification remains a legacy transition and comparison baseline. Compare equal source semantics and evidence strength, not identical generated Boogie text; track the migration in [PLAN §2.7](PLAN.md#27-native-verification-ir-and-certified-vcg).

**Status:** Planned; implementation and comparative results are not claimed.  
**First target:** Five representative programs through the ordinary LLMLang authoring, verification, publication, and build path.  
**Baseline:** Existing scalar contracts, limited modular-call proofs, bounded buffer/record checks, and accepted structure and domain contracts. These are starting points, not general coverage.

## 1. Goal and boundaries

Match the ability to state and prove the same sequential properties for a
reference corpus, without weaker specifications, handwritten patches to
generated Boogie, or extra undischarged assumptions. Compare capabilities
and proof effort; do not copy syntax or claim complete Dafny parity.
[Official Dafny reference](https://dafny.org/v4.11.0/DafnyRef/DafnyRef.html) ·
[LLMLang construct matrix](research/formal-verification/RT-07/RT-07-DAFNY-CONSTRUCT-TRANSFER-2026-11-25.md)

Use one versioned typed SPG for execution and verification. Retain the
existing contract attachment, exact call pins, and the distinction between
proving a caller under a required contract and proving that the exact
provider meets it. Borrowing can discharge an applicable memory premise,
but does not by itself prove a function's postcondition or frame. Keep
mathematical specification values separate from machine arithmetic.

[Scalar contract baseline](draft/adr/037-scalar-contract-language.md) ·
[Shared semantics](draft/adr/039-unified-compilation-and-contract-verification.md) ·
[Verification routes](draft/adr/018-formal-verification-backends.md) ·
[Modular closure evidence](research/formal-verification/RT-07/RT-07-DAFNY-MODULAR-PROOF-CLOSURE-2026-11-25.md)

A bounded loop may reduce proof effort by construction. Unrestricted loops
and recursion remain available in applicable execution profiles. Prove
termination only where required by the relevant contract or proof context;
if it is not required, prove safety and the postcondition on normal
return without claiming termination. A timeout is not a divergence result.

Out of scope for the first release: general coinduction, complete iterator
or module-refinement parity, and concurrent protocol verification. TLA+
addresses a different question; its results do not count toward this
sequential gate. Treat new semantics or syntax that needs architectural
approval as a separate decision and do not infer acceptance from this plan.

```mermaid
flowchart LR
    B["D00: baseline and shared corpus"] --> C["D01: callable contracts"]
    C --> S["D02: old state and frames"]
    S --> L["D03: loops and termination"]
    C --> Q["D04: quantified models"]
    L --> F["D05: copy and binary search"]
    Q --> F
    F --> G["D06: checked proof helpers"]
    G --> R["D07: sort, state and recursion"]
    R --> P["D08: release and parity receipt"]
```

The first vertical slice uses bounded range copying to exercise loops
and state together. Binary search adds an ordered data property and a
termination measure not supplied by an automatic range iterator.

## 2. Implementation stages

### D00. Establish the common corpus and current coverage

**Depends on:** none.  
Pin the baseline repository revision, Dafny version, target, tool
versions, proof budgets, and task fixtures. Write both languages'
specifications against the same abstract state, inputs, postconditions,
failure policy and termination claim. Account explicitly for mathematical
integers in Dafny versus fixed-width values in the LLMLang executable:
either match the machine range on both sides or report machine-specific
obligations separately. Inventory each requirement as implemented for
the exact profile, partially implemented, proposed, or unsupported.

**Exit:** Each case below has a positive and a faulty variant, an explicit
shared specification and baseline verdicts. If a case cannot yet be
authored or verified, record the missing construct instead of weakening
the case.

### D01. Complete the callable contract slice

**Depends on:** D00.  
Reuse typed `requires` and `ensures`; check expression definedness,
entry assumptions, normal returns and any explicitly specified failure
outcomes. Generate separate caller-site, body-conformance and
public-contract refinement obligations. Admit different provider and
required contract hashes only with valid refinement and matching evidence.
Keep assumed foreign contracts visible. Avoid adopting checked
callbacks or broader package profiles as prerequisites for ordinary
direct calls.

**Exit:** A valid call verifies; a call violating a precondition fails at
the call site. A bad body or incompatible substitute fails publication
even when the caller can be checked against the declaration alone.
Negative fixtures include strengthened preconditions, weakened
postconditions and reuse of stale evidence.

### D02. Model state snapshots, aliases and footprints

**Depends on:** D01.  
Define the referenced snapshot for `old`-style terms, including which
object and region identity is preserved across state changes.
Distinguish permitted reads and writes from final-state equality:
a temporary write followed by restoration still violates a write
frame if writes there are forbidden. Derive footprints through checked
ownership, borrows, projections and exact callee summaries when possible.
Permit explicit checked frame constraints when inference is insufficient.
Do not treat an unknown effect as empty or disjointness as established
from different variable names.

**Exit:** Verify a non-overlapping slice update with an explicit old-state
relation. Reject a forbidden write, including a write followed by
restoration, an invalid alias, and a call without verified or separately
admitted effect evidence. Check both direct writes and writes through a
legal mutable alias.

### D03. Add general loop obligations and termination

**Depends on:** D02.  
Generate separate obligations for loop entry, preservation, exit and each
early exit that reaches the contract boundary. Keep variable and heap
frames distinct. For the proposed bounded `for` slice, check a fixed
half-open range with bounds evaluated once and an immutable index.
Derive traversal bounds and advancement without a handwritten metric.
Termination of the body remains a separate obligation. For general
loops and recursive calls, support a well-founded decreasing measure,
first mathematical naturals, then lexicographic tuples. Carry the
termination obligation across calls; do not infer it from the absence
of a timeout or from a bounded test run.

**Exit:** Verify normal and empty traversals, a general loop using a
measure, and correct early-exit reasoning. Reject a changed index,
off-by-one access, nondecreasing measure and a potentially diverging
callee where termination is required. Do not reject an otherwise valid
partial-correctness obligation solely for lacking a termination claim.

### D04. Add quantified collection specifications

**Depends on:** D01; integrate old-state reads with D02.  
Introduce typed, pure, reusable predicates over mathematical integers,
sequences, sets and multisets. Add `forall` and `exists` first over
the index and element domains used by the corpus. Specify binding,
definedness, extensional equality and conversions from executable
values. Lower common index-range, slice, sortedness and membership
properties without requiring per-algorithm predicate kinds. Keep solver
guidance separate from contract truth and report incompleteness honestly.

**Exit:** Express copy equality, no-match regions, sortedness and
permutation using the same typed constructs. Reject ill-scoped
quantifiers and undefined reads. A false bound or permutation claim
must not become vacuously true because of a weakened domain.

### D05. Ship the first two end-to-end cases

**Depends on:** D02–D04.  
Author range copying and binary search through the normal Toolchain path.
Run authoring, verification, publication, fresh import and native
execution. Use the same typed bodies for checking and compilation.
Start with explicit invariants; inferred facts are optional and must be
checked against the same obligations. Capture diagnostics with source
locations for the faulty variants.

**Exit:** Copy and binary search meet their matched specifications,
including bounds and termination. Both faults are rejected for the
intended reason. No fixture-specific verifier rule or generated Boogie
edit is used.

### D06. Add reusable proof-only support

**Depends on:** D04 and D05.  
Support checked intermediate assertions, reusable lemmas with explicit
premises, and ghost witnesses or history that cannot influence executable
control flow, values or effects. Start with induction on natural numbers
and on one inductive datatype. Keep lemma statements and dependencies
exactly bound to evidence. Isolate obligations for diagnostics and
report proved, refuted, inconclusive and unsupported separately;
counterexamples must correspond to the source claim.

**Exit:** Reuse one checked collection lemma in more than one caller.
Reject a false lemma, an unavailable premise, and a ghost-to-runtime
dependency. Verify that changing proof-only material cannot change
observable execution. A solver timeout must not be reported as either
a proof or a counterexample.

### D07. Complete the state, sorting and recursion cases

**Depends on:** D02, D03, D04 and D06.  
Use the same collection logic for an in-place sort with permutation
preservation. Lift state obligations to linked objects under the accepted
structure/domain rules. Check invariants at their declared write and
observation boundaries; do not replace them with a check only at
function exit. Verify structural recursion over a tree, including
the recursive measure and checked induction or lemma reuse.
[Structure contracts](draft/adr/026-structure-contracts-and-invariant-verification.md) ·
[Existing class implementation plan](plan-classes.md)

**Exit:** Each remaining program proves the required behaviors and the
faulty counterpart is refused at the expected obligation. Missing body
proofs, unclear frames or unsupported object observations block the gate.

### D08. Admit and measure the first parity profile

**Depends on:** D05 and D07.  
Register the exact supported profile and evidence policy. Put the positive
and negative corpus in CI. Record source and contract identities, resolved
dependencies, tool versions, flags, target, backend budgets, and whether
proofs depend on assumptions or cached artifacts. Compare proof
completion, unchecked assumptions, annotations, diagnostic quality and
time on the shared corpus. Report timings only with the underlying data
and reproducible commands. Do not compare unlike arithmetic models or
count a passed bounded check as an unrestricted proof.

**Exit:** Both toolchains verify the five positive programs with the same
required properties and reject the deliberate faults. Ordinary LLMLang
publication can reproduce the verdict from a fresh checkout. Report
outstanding differences explicitly. This establishes corpus parity only.

## 3. Shared acceptance corpus

| Case | Required property | Deliberate fault |
| --- | --- | --- |
| P01. Copy a slice | Copy exactly the selected range from the initial source; preserve destination outside the range, stay in bounds and terminate. Cover length zero. | Write the next slot instead of the current slot. |
| P02. Binary search | For a sorted slice, return an in-bounds match or prove that no index contains the key; terminate with shrinking search bounds. Cover empty input and duplicates without requiring the first match. | Fail to shrink one branch of the search interval. |
| P03. In-place sort | Return a sorted slice with the same multiset of elements; preserve values outside the slice and terminate. Cover duplicates. | Replace one element with a different value while keeping the result sorted on a witness input. |
| P04. Update a linked structure | Preserve the object and cross-object invariants, update the intended links, and preserve unrelated objects at the applicable observation boundaries. | Update one side of a bidirectional link but not the other. |
| P05. Recursive tree traversal | Count the nodes according to the specification, check machine bounds where applicable, and prove a strict structural decrease on each recursive call. | Count one child twice and omit the other; use an asymmetric witness. |

## 4. First implementation pull request

Start with D00 and D01 on the existing production entry points. Then
deliver D02–D03 and just the D04 slice terms needed for P01: exact
old-state relation, writable range, loop obligations and a realistic
off-by-one negative control. Do not postpone the native replay and
publication check until all proof-language features are complete.
