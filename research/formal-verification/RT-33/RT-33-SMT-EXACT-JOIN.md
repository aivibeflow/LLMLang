# RT-33 Exact joins of theory models

**Study** `smt-20-31-theory-combination` · **Experiment** `SMT-EXACT-JOIN-01` · **Criteria** c3 and c4 remain open.

**Outcome** Supported for the executable Lean reference under proved projection and compatibility conditions. No native adoption or decision requested under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and registration

When can two local procedures give a complete joint decision, with a model or a replayable explanation of inconsistency? The [shared function](RT-33-SMT-SHARED-FUNCTION-LIA.md) and [ordinary composition](RT-33-SMT-SHARED-STATE-COMBINATION.md) experiments isolate specific conflicting projections. The new test quantifies over arbitrary private model types, including infinite types. A finite list of representatives is enough **only if every realizable shared value occurs among locally valid rows**. This is stronger than having a local satisfiability solver.

Baseline `fc466d203ee400e5f3d482fa11819860e5d53777`. On `work-1098-smt-theory-dec25`, remote branch lookup confirmed [protocol](SMT-EXACT-JOIN-01/protocol.json) `b0b685c2f2b6d3955d443447d568a7185a048371` before implementation and [extension](SMT-EXACT-JOIN-01/extension.json) `ad7dd5589dadc400f9cdc15cd72847c067ab543b` before additional tests. The extension followed initial profile checks and added independent interface adequacy, omission and interval tests. Both sets ran together in a clean checkout of `13e7557b5838a05cf78bd627b7034d1f50de4e0f`. Publication was verified on this integration input branch only. No shared branch was changed.

## c4 · Semantic contract and independent checks

In [Join.lean](SMT-EXACT-JOIN-01/Join.lean), a side supplies a proposition on models, an executable test proved equivalent to it, a key function and a proved cover. Keys have one common type and decidable equality. The specification quantifies over all models without inspecting either list. The theorem `glue` recasts joint truth as existence of one shared interpretation with two local witnesses. The theorem `covered` derives representative sufficiency, allowing different private witnesses. Duplicate representatives are harmless. Empty covers require local impossibility.

```mermaid
flowchart TD
    S[Two local specifications and shared slots] --> A[Prove key adequacy and covers]
    A --> P[Find a satisfying pair in the product]
    P --> M[Two model values]
    P --> R[Exclusion bit per left row]
    M --> C[Check both predicates and key equality]
    R --> X[Replay local failure or exclude every right match]
    C --> G[Check requested polarity, subject and budget]
    X --> G
    U[Absent side or unresolved result] --> F[Refuse]
```

The diagram separates product search from the two replay paths. Model replay accepts any valid pair, including witnesses outside the candidate tables. A false proof bit requires local failure. A true bit requires local success and every right row to fail locally or disagree on the key. `exclusions` proves the precise ordered list condition by induction. `proofRule` then equates successful replay with the canonical bit list and semantic inconsistency. The checker never invokes search. It shares the reflected predicates, covers and Lean kernel with the producer. `exactDecision` proves the returned polarity iff joint truth. `merge` constructs another covered side for further compositions retaining the same interface.

[Interface.lean](SMT-EXACT-JOIN-01/Interface.lean) gives clients a separate relation on the two models. Under both directions of equivalence between this relation and key agreement on valid models, `transfer` proves existence of acceptable evidence iff the requested polarity is correct at sufficient budget. `slots` proves ordered vectors agree iff each finite position agrees. The client must account for every shared interpretation, including function behavior when relevant. Equality patterns alone need not determine values.

**Falsifying control.** The only local models are (true,true) and (true,false). Projecting only the first slot yields SAT. Both slots yield UNSAT. The theorem `inadequate` refutes the transfer premise for the shorter key. This also explains why an arbitrary key supplied by a translator cannot be trusted without correspondence evidence.

**Required admission.** `missing` rejects absent sides for all outputs. `admission` and `refusal` exclude disabled, underfunded, unsupported and unknown evidence for either requested polarity, including replay attempts with valid certificates when disabled or underfunded. The structural budget is left length times one plus right length, i.e. L × (1 + R). It bounds candidate accounting only. Actual evaluation, allocation and proof costs may be much higher. Full product search trades potentially large tables for an elementary completeness argument without assuming general amalgamation of independent models.

## c3 · Procedures, models and local rules

[Profiles.lean](SMT-EXACT-JOIN-01/Profiles.lean) defines reflected predicates on arbitrary model types. Each row below feeds the same exact model and exclusion calculus through a complete finite model domain or a separately proved cover. Missing implementations or covers must be represented by an absent side. The final column names gaps in this reference.

| SMT | Model and independently checked local rule | Outside this rule |
| --- | --- | --- |
| 20 | Implication via Boolean evaluation and propositional implication | CNF translation |
| 21 | Arbitrary-width addition compared by natural remainder modulo 2^w | Bit blasting, signed shift and overflow lowering |
| 22 | Two observations admit one total function iff equal arguments have equal replies, with explicit extension | General term graphs and closure explanations |
| 23 | Exact rational order by cross multiplication with positive denominators | Simplex search |
| 24 | Closed integer interval membership and enumeration, fixed-difference projection | General cuts and branching |
| 25 | Read after one write iff an updated function satisfies the write and all frame equations | General array disequality witnesses |
| 26 | Packed zero test by residue iff encoding is positive or negative zero | Rounding, NaN and other FP operations |
| 27 | Optional value discriminator iff a constructor payload exists | Recursive datatype reasoning |
| 28 | Concatenation length by summing lengths over arbitrary list elements | General string equations and encodings |
| 29 | Exact integer product predicate by decidable equality | Unbounded nonlinear search and real arithmetic |
| 30 | Scoped pair environment and list traversal iff body holds on every member | Unrestricted instantiation and trigger selection |

Integer product and interval atoms rely directly on Lean integer operations. No separate arithmetic backend is certified. `bounded` derives coverage for arbitrary reflected predicates over any inclusive integer interval. `overlap` independently reduces plain interval SAT to maximum lower bound at most minimum upper bound, including reversed bounds. `differences` handles unbounded private integer pairs with x = y + d, sharing x − y. A singleton covers each diagonal and joint satisfiability is exactly equality of the two offsets.

## Results and reproduction

[Raw receipt and axiom dependencies](SMT-EXACT-JOIN-01/receipt.txt) include source hashes. Each profile maps false and true to the corresponding key, fixes the left input true and requests SAT against true and UNSAT against false. The four Boolean columns are the two evaluations and the two acceptance checks. All 22/22 requests passed at six units. All 12/12 negative controls returned false, including budget five, missing or extra bits, changed query, stale tag and flipped polarity. The final pair is the omitted-field control. These are deterministic discriminators. The kernel checks the expected lists separately from runtime printing. No statistical comparison or timing claim is made.

Run from the repository root with Linux coreutils and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` on PATH or set LEAN_436 to the executable.

```sh
sh research/formal-verification/RT-33/SMT-EXACT-JOIN-01/reproduce.sh
```

The [runner](SMT-EXACT-JOIN-01/reproduce.sh) builds fresh modules with warnings fatal and 180 seconds per module, then compares the entire receipt. During development, direct rational division literals blocked kernel reduction of the expected list. Explicit reduced numerator and denominator records preserved the values and allowed kernel checking. Earlier proof elaboration errors were repaired before full replay. The final axiom audit uses at most propext, Classical.choice and Quot.sound. It does not verify Lean code generation. Diagram flow was checked against the definitions. Hosted rendering remains unverified.

## Remaining work

The typed reference has no parser or native integration. Availability and natural-number subject identity are client inputs. Rechecking against the actual predicates protects semantic validity but cannot prove canonical source, scope, assumptions, version or policy identity. For c4, derive the entire interface from the ordinary typed graph, prove slot adequacy, and replay the omission and unknown cases through required native admission. For c3, implement the missing family procedures in the table and check their model reconstruction and explanations against the corresponding semantics. The earlier ordinary solver observations remain separate evidence. Neither a reference proof nor a passing comparison upgrades a solver verdict to independently checked native evidence.
