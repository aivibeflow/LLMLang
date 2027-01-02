# RT-33 initial checked capability and semantics profile

This profile makes the [SMT-02/04 readiness findings](RT-33-SMT-INITIAL-RESEARCH-READINESS.md) actionable. The [capability manifest](SMT-INITIAL-CAPABILITIES-01/capabilities.json) identifies the exact initial fixture families, sorts, semantics and bounds eligible for research replay. Each entry states what its evidence establishes and names artifacts by digest. Language semantics and production admission remain governed by the [accepted verification architecture](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Canonical input and evidence boundary

Use the existing typed relational query. Its identity binds declared sorts and unique names, ordered assertion terms and active assumptions, satisfiability or negated-contract polarity, profile, scope and source subject. The solver wire is a derived input with its own identity. A model also binds its typed projection back to named source values. A proof binds its exact subject, transport and checker policy. The manifest records these logical fields without adding a production schema. [RT-07 relational query representation](../RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md)

```mermaid
flowchart LR
  Subject[Source and scope] --> Typed[Canonical typed query and polarity]
  Profile[One declared capability] --> Typed
  Typed --> Sort[Validate declarations, sorts and active assumptions]
  Sort --> Encode[Bind exact transport]
  Encode --> Route[Replay with the matching proof or model checker]
  Typed --> Projection[Preserve typed source projection]
  Projection --> Route
  Route --> Checked[Record evidence for the bound scope]
  Sort --> Refuse[Preserve unsupported, invalid or unresolved disposition]
  Route --> Refuse
```

The query and its proof or model carry distinct identities. Identical wire bytes can name different source Booleans or belong to different jobs. Repeated check syntax also requires the active context. [Incremental scalar contexts](RT-33-NATIVE-VCG-INCREMENTAL.md) · [Parallel typed projection](RT-33-SMT-PARALLEL-TYPED-PROJECTION.md)

## Checked fragments

| Profile | Semantics and eligible scope | Evidence |
| --- | --- | --- |
| `cnf_bool_3` | A signed literal denotes its named Boolean or its negation. A clause is a disjunction and an empty clause is false. A CNF is a conjunction and an empty CNF is true. Preserve the signed rows and clause order. The text profile admits 1–3 variables, at most 32 clauses and at most 1,024 ASCII input bytes. | Independently checked decoded rows and paired ordered LRAT controls. [Canonical signed DIMACS](RT-33-LLMLANG-LRAT-DIMACS.md) |
| `bool_counterexample` | Total Boolean negation, disjunction, implication and same-sort equality on selected terms. A counterexample satisfies the negated implication. Wire symbols can denote different source Booleans in different jobs. The selected Alethe block exports the clause carrying its discharged guard. | Exhaustive two-Boolean projection fixture and independent proofs of a scoped Boolean query. [Typed projection](RT-33-SMT-PARALLEL-TYPED-PROJECTION.md) · [Scoped Alethe](RT-33-SMT-ALETHE-SUBPROOF-SCOPE.md) |
| `scalar_affine_int` | Mathematical integers are unbounded. The typed envelope covers affine terms and Boolean comparisons, including same-sort conditionals and multiplication by an integer literal. The one-input fixtures include an explicit inclusive domain. Machine error paths and checked results carry distinct terms and guards. | Twenty-three exact coverage, overlap, outcome and feasibility questions. Kernel labels cover the archived queries. [Typed scalar queries](RT-33-NATIVE-VCG-DIRECT-SMT.md) · [Independent replay](RT-33-NATIVE-VCG-INDEPENDENT.md) |
| `affine_rational_rows` | Two rational coordinates use signed numerators and one positive shared denominator. The certificate applies one nonnegative integer weight to each ordered, non-strict, integer-coefficient bound. Both weighted columns must cancel and the weighted bound must be strictly negative. The wire admits at most eight rows or weights, 2,048 bytes and integer tokens of magnitude at most 32. | Exact bound certificate rule and independent refutations or rational witness controls. [Rational combination evidence](RT-33-LINEAR-CERTIFICATE-BINDING.md) |
| `checked_bv4` | Signed words range from −8 to 7 and unsigned words from 0 to 15. Checked addition and valid-count shifts return a value only when the mathematical result fits. An unsigned shift count above three produces an invalid-count tag. Signed division produces a zero-divisor error, overflow for −8 divided by −1, or a value truncated toward zero. Use the raw total `bvsdiv` word only on the guarded value branch. Mathematical SMT-LIB `div` has separate Euclidean semantics and an under-specified value at zero divisors. | Kernel reductions over all four-bit operand pairs and separate external wire observations. [Checked bit-vector operations](RT-33-TINY-BV-CHECKED-BOUNDARY.md) · [Guarded division](RT-33-SMT-INITIAL-RESEARCH-READINESS.md#division-semantics-and-checked-correspondence) |
| `typed_array_frame` | Total arrays map an index sort to a separately typed element sort. Extensional equality means all reads agree. Reading a stored index yields the written value, and reading elsewhere preserves the original. Distinct write indices suffice for commuting the final stores. | Eight frozen QF_AX queries, Lean frame laws and finite witnesses for the selected SAT queries. [Array frames](RT-33-SMT-ARRAY-FRAME.md) · [Finite model replay](RT-33-SMT-ARRAY-MODELS.md) |
| `int_array_header` | The combined fixture has two ordered stores and one protected read. Each positive-offset premise separates its own destination from the header. The second update consumes the first update's array. The payload destinations may alias. | Kernel frame composition, a counterexample for omitting either guard and a shared-payload witness. [Two ordered writes](RT-33-SMT-ARRAY-HEADER-FRAME.md) |

The fragments do not compose automatically. Unlisted widths, operations and theory combinations stay unsupported. A modeled division-by-zero error is a source outcome distinct from malformed input, a missing certificate, an unknown result or an exceeded limit. Review those conditions independently before assigning any checked SAT or UNSAT label.

## Refusals attached to the canonical boundary

| Boundary | Archived controls |
| --- | --- |
| Declaration sorts and typed lowering | An equality between an integer and a Boolean fails typed operand validation. The mixed-sort division is refused by both external engines, with Z3 printing a trailing `sat` after its error. The array adapter rejects an element used as index and an index used as element. |
| Formula, scope, polarity and assumptions | Inserted assumptions, narrowed domains and replaced polarity fail exact scalar binding. Reordered affine bounds and stale contexts refuse an otherwise plausible certificate. Omitting either array guard invalidates the frame premise and supplies a counterexample. |
| Projection and local proof scope | The same wire model with a foreign typed projection fails witness admission. Reference to a local Alethe step after its block closes is refused. The fixture's explicit annotation profile also refuses a missing discharge identifier. |
| Exact syntax and proof checking | CRLF formula bytes violate the narrow DIMACS profile. A swapped or reordered formula cannot use the original certificate. Deleted hints, missing empty endings, trailing steps and oversize proofs are refused. Unsupported affine rules and missing certificates have separate dispositions. |

The [manifest observation entries](SMT-INITIAL-CAPABILITIES-01/capabilities.json) associate each archived check with a boundary and a JSON pointer into an exact receipt. Cases such as arbitrary widths, quantifiers or unlisted theory combinations remain deliberate exclusions from this research profile. The positive and negative entries preserve the scope of what was actually executed.

## Selected experimental certificate

Use **ordered ASCII text LRAT with RUP and scoped deletion** for `cnf_bool_3` experiments. Reverse unit propagation (RUP) supplies earlier clause IDs that independently justify a derived clause under its negation. Additions have consecutive IDs. Hints refer to live clauses and a deletion names distinct live clauses. The last action adds the proof's unique empty clause. The proof admits at most 4,096 bytes and 64 actions. The checker consumes the exact signed DIMACS formula and retains the original clause order and IDs. [Lean LRAT baseline](RT-33-LRAT-CHECKER-BASELINE.md) · [DIMACS binding proof](RT-33-LLMLANG-LRAT-DIMACS.md)

This selection is scoped to the propositional checker experiment. DRAT remains a comparison route, CPC and Alethe have separate SMT evidence scopes, and LFSC evidence for the examined release remains source-level. Binary LRAT, general RAT, wider SMT theory certificate coverage, production VIR correspondence and deployed checker qualification remain open. [Format comparison](RT-33-SMT-PROOF-INVENTORY.md)

## Manifest replay

The [validator](SMT-INITIAL-CAPABILITIES-01/check.py) reads 11 digest-pinned receipts directly, imports no producer logic and checks 27 outcome references. It independently reconstructs the five frozen family counts, 1,024 finite addition and shift outcomes and 256 division outcomes. The [audit receipt](SMT-INITIAL-CAPABILITIES-01/evidence.json) records the seven profiles and experimental selection. The original linked reports document tool replay for each fixture.

```sh
study=research/formal-verification/RT-33/SMT-INITIAL-CAPABILITIES-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

Both runs produced byte-identical receipts. The diagram was compared with the pinned observations. Hosted rendering was outside local validation. The wider SMT-01–06 group and production integration remain open.
