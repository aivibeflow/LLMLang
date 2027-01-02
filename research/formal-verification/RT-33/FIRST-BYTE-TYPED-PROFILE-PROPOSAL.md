# RT-33 proposal for a typed byte traversal obligation

**Owner review only.** This design extends the [prerequisite note](SMT-COMBINATION-PREREQUISITE.md)
at `6583f284c2e4fc0fed8aea79c46b5c760682c4c2`. It has no normative force.
No implementation, experiment, registration, trust change or criterion verdict
is proposed here. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
leaves the internal representation open.

## Decision requested

Choose whether to scope a first inspection profile to checked 64-bit
`Usize`, immutable byte slices and a single guarded prefix binder. Decide
whether it should have its own version or share the relational IR's next
version. I recommend a separate `traversal/v1` with the rules below.
Approving the design would leave checker qualification and admission separate.

| Option | Consequence for the ordinary traversal |
| --- | --- |
| Keep [Scenario 32 v2](../RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md) | Its Bool/Int vocabulary excludes arrays and quantifiers. Enumerating a sample prefix loses the symbolic length. Retain its existing rejection behavior. |
| Extend the common term grammar in a new version | Shares declarations and exporters but requires every consumer to distinguish supported profiles and reject unfamiliar sorts and binders. |
| Separate traversal profile | Reuses ordered declarations and typed trees. Limits decoder changes to traversal consumers at the cost of maintaining a second schema. |

## Proposed meaning

Use the [maintained body and contract](../../../draft/build/server/stdlib_io_packages.py)
at lines 516–539 and the resolved SPG selected by
[sequence_proof.rs](../../../draft/src/server/sequence_proof.rs) at lines
2605–2634. Apply rules by typed operation and resolved intrinsic identity,
independent of function names. The inspection boundary is before
`sequence_job` stores query text. The ordinary solver path stays unchanged.

| Term | Independent interpretation |
| --- | --- |
| Bool, Int, BV8 | Truth values, mathematical integers and eight-bit patterns. Equality requires identical scalar sorts. Byte equality compares all bits. No implicit casts. |
| Array(T) | Total functions from Int to T for T in Bool, Int or BV8. Retain even the unused `yielded` declaration for exact correspondence. No array equality. |
| select(a,i), store(a,i,v) | Read a(i). A store returns a new function mapping i to v, preserving every other address. Require integer indices and matching element sorts. Only the recording array is updated here. |
| prefix(n,p) | Evaluate integer n outside the binder. For every integer j with 0 ≤ j < n require Boolean p under j. Empty ranges are true. No nested binders, free bound slots or finite enumeration cutoff. |
| Scalar operations | Boolean constants, negation, ordered conjunction and disjunction, implication, scalar equality, integer literals, addition and integer comparisons <, ≤ and >. Reject every other operation. |

For the current target, M = 2⁶⁴ − 1. Constrain length to [0,M].
Track nonnegativity through literals, invariant and addition. Each source
index addition needs a path-local proof that the mathematical sum fits
[0,M]. Keep the emitted upper-bound check and identify the lower-bound
derivation. A failed check is a violation. Never assume the sum fits or
wrap it. Require 0 ≤ i < length before a source byte read. Total logical
arrays confer no source access rights. The observation count is a ghost
integer, distinct from the source cursor even when the invariant equates them.

The following proposed data flow explains the shared identity required by
`observe` and `false_prefix` (lines 166–177 and 355–365).

~~~mermaid
flowchart LR
  I[Checked index i] --> R[Read bytes at i]
  I --> S[Store i at old count in indices]
  S --> H[Updated history]
  J[Bound integer j] --> P[Read history at j and require j]
  H --> P
  J --> B[Read bytes at j and exclude needle]
  R --> C[Compare with needle]
~~~

One observation records the very index read and advances the count by one.
The prefix uses one j for both reads. At loop entry its limit is the count.
A successful return requires the matching recorded position and excludes
earlier matches. Exhaustion excludes matches across the full length.

## Identity and correspondence

Proposed canonical bytes are compact UTF-8 JSON arrays with fixed positional
fields, ASCII tags, no whitespace or BOM and no objects. Encode integers as
minimal decimal strings without plus signs, leading zeros or negative zero.
Encode opaque bytes as lowercase hex. Reject noncanonical re-encodings,
duplicate identities, missing fields, unknown versions and ill-sorted terms.

- Encode a term as `[tag,sort,...operands]`. Use lowercase operation names,
  scalar sort names above and `["Array",T]`. Free references use declaration
  ordinals in generator order. Bind each declaration to its resolved source
  identity or unique ghost role. A bound reference is `["bound","Int","0"]`
  only inside the prefix body. Renaming the binder leaves bytes unchanged.
  Never equate variables by spelling or current value.
- Encode the semantic record in order as
  `["traversal/v1",subject,profile,declarations,premises,claims,"violation"]`.
  Subject binds resolved SPG revision, exact body bytes, signature,
  implementation, interface if applicable, contract, rule, verification role
  and ordered provider/intrinsic closure. Profile binds language and component
  versions, target, numeric and effect models, VIR and VCG versions.
  Preserve ordered typed premises with origins, including explicit empty lists.
  Each claim carries source location, phase, path assumptions and conclusion.
  The violation is the disjunction of paths satisfying their assumptions and
  falsifying their conclusions, under the common premises.
- Keep a separate correspondence record binding the SHA-256 of those bytes,
  renderer version, ordered claim-to-assertion locations, exact query bytes,
  solver assumptions, policy and checker version. Compare the complete
  records, including role, even when two queries coincide. A digest alone
  supplies no semantic evidence.

## Future acceptance criteria

1. Independently derive the source steps and interpret the typed tree using
   the mathematical rules above. Separately decode the actual emitted query.
   Require matching declarations, bounds, store order, scoped variables,
   path guards, polarity and all initiation, body, preservation, progress
   and exit claims for both body conformance and public refinement.
   Require byte-exact rendering under the pinned adapter. The
   [prior bounded interpreter](SMT-FIRST-BYTE-COMBINATION-01/audit.py)
   caps prefix replay at four and cannot establish arbitrary-length agreement.
2. Use the [existing source variants](SMT-FIRST-BYTE-COMBINATION-01/bodies.json).
   Preserve counterexample paths for reversed comparison, skipped byte and
   shifted return. Keep the unsupported needle expression unsupported.
   Reject capture, split index identities, stale stores, changed byte widths,
   missing overflow claims, altered premises and swapped roles or query bytes.
3. A future combined checker would need independent proof replay for UNSAT
   or one joint interpretation satisfying every premise and the violation
   for SAT. A validated violation refutes the claim. Require identical checks
   for fresh and cached evidence. Unsupported rules, missing evidence and
   inconclusive outcomes cannot satisfy a required obligation under
   [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

Defer other targets, mutable source slices, unrestricted quantification,
proof formats, resource budgets, mechanized correspondence and any change
to verification or publication gates. Both c3 and c4 remain open.
