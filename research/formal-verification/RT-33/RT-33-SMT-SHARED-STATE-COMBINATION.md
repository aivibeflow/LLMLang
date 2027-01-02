# RT-33 ordinary shared Boolean and integer state composition

**Registry study ID:** `smt-20-31-theory-combination`, criterion c4.

**Experiment:** `SMT-SHARED-STATE-COMBINATION-01`

**Baseline:** `0bbb18f085bb698f70aa097c048a192b5d7f0ee54`

**Evidence type:** Ordinary typed gate decisions, exact solver transport, independently grounded finite semantics and Lean proofs.

**Status:** Completed for the exact scoped composition and refusal controls. The original criterion remains open.

**Decision status:** No decision requested.

## Problem and hypotheses

Can the ordinary Toolchain distinguish individually satisfiable state contracts from a conflicting conjunction when both describe the same nested fields? A component owns `amount : I64` and `active : Bool`. Its invariant requires `0 ≤ amount ≤ 2` and `active = (amount ≥ 1)`. An enclosing declaration addresses those same fields as `part.amount` and `part.active` and separately requires `amount ≥ 1` and `active = false`. Each declaration has a model by itself. Together they force `active` true and false. The [protocol](SMT-SHARED-STATE-COMBINATION-01/protocol.json) fixes both requirement relaxations, a sort mismatch, a genuine joint resource-limit control and two exact constructor probes.

## Prior art and alternatives

The [detached shared-function study](RT-33-SMT-SHARED-FUNCTION-LIA.md) independently checks when linear integer constraints and uninterpreted-function congruence share a model. The [flat mixed construction study](../RT-07/RT-07-ALETHE-MIXED-STATE-PREMISES.md) checks a different Boolean and arithmetic conjunction through an ordinary construction route. The [earlier composition comparison](RT-33-VCG-COMPOSITION-PHASE.md) uses one integer field. The present fixture tests linking a Boolean field to an arithmetic comparison through the same actual embedded component and ordinary composition gate. The logic of this fixture has scalar Boolean values and linear integer arithmetic, with shared fields produced by the ordinary typed graph. Uninterpreted functions and general combined model reconstruction remain separate work.

## Model and experiments

```mermaid
flowchart LR
    L[Leaf links Bool active to amount >= 1] --> F[Shared fields under Outer.part]
    R[Root requires amount >= 1 and active false] --> F
    L --> A[Local compatibility SAT]
    R --> B[Local compatibility SAT]
    F --> Z[Ordinary joint Z3 check]
    Z --> X[Conflict core and required commit refusal]
    Z --> U[Joint-only resource UNKNOWN and required commit refusal]
    F --> O[Two compatible requirement controls publish]
    F --> W[Finite truth-table check and Lean contradiction]
```

The [authoring runner](SMT-SHARED-STATE-COMBINATION-01/check.py) uses the exact embedded `Leaf` implementation in `Outer` and gives both declarations required static state contracts. The reference export for declaration-only qualification returns zero and has a plain contract. It does not construct the state. Separate nested constructor probes return the same declared type with `amount = 0` and different flags. Both constructors run through ordinary verification with required state obligations. A wrong-sort arm compares `part.active` against integer zero at authoring.

The [audit](SMT-SHARED-STATE-COMBINATION-01/audit.py) evaluates the actual typed authoring predicates over an independent six-value carrier with `amount ∈ {0,1,2}` and either Boolean. It locates the one mapped Int and one mapped Bool in each applicable joint wire, and compares named formulas and exact root/component origin pins. Independently grounded Z3 executions query all six assignments per captured formula. Returned models and the conflict core are checked against the independent oracle. A local transparent launcher applies Z3's native numerical `:rlimit 1` only to the four-named-rule joint request in the budget arm. The two individual requests keep the unbounded numerical setting within the same normal server deadline. The launcher forwards the actual solver response.

## Results

| Ordinary case | Independent root / leaf / joint satisfying assignments out of six | Ordinary result |
| --- | --- | --- |
| Conflicting rules | 2 / 3 / 0 | Root and leaf individually `VERIFIED`. Joint `REJECTED`; commit `VerificationFailed`. |
| Relax amount floor to zero | 3 / 3 / 1 | Joint `VERIFIED` with `(0,false)`; commit publishes. |
| Omit root `active=false` | 4 / 3 / 2 | Joint `VERIFIED` with `(1,true)`; commit publishes. |
| Conflict with joint numerical resource limit | 2 / 3 / 0 upon unrestricted finite replay | Individual SAT retained. Actual joint `UNKNOWN` with `canceled`; commit `VerificationFailed`. |
| Well-typed nested constructor, amount zero and active false | 3 / 3 / 1 for the declaration scopes | Composition `VERIFIED`. Four constructor rule rows remain `UNSUPPORTED`; commit refuses. |
| Wrong-flag constructor, amount zero and active true | 3 / 3 / 1 for the declaration scopes | Composition `VERIFIED`. Four constructor rule rows remain `UNSUPPORTED`; commit refuses. |
| Bool compared to Int | Outside the typed sets | `ValidationFailed` for incompatible predicate operands. No solver dispatch. |

The conflict core contains both root constraints and the leaf's linking equality. The leaf range constraint remains outside the core. That separation accounts for why independently valid component witnesses cannot be chosen as one shared value without examining their conjunction. The positive commits retain the exact authored structures. The recorded composition dispositions are ordinary report rows, with no extra persisted `structure_contract_check` run observed for the declaration-only marker and structure subjects.

### Negative and undecided cases

With the numerical resource limit, both compatibility checks still receive SAT and return real root and leaf witnesses. Z3's exact reported reason is `canceled` for the joint query with `:rlimit 1`. This is a controlled backend budget exhaustion, and no user cancellation request was issued. The joint request has the same formula as the normal conflict case. No checked evidence or model is admitted for that UNKNOWN. The ordinary required commit repeats the UNKNOWN and refuses publication. The typed sort refusal takes an earlier path without any backend transaction. The two constructor outcomes isolate the absence of source construction proof even when the attached aggregate declarations are consistent.

Both seeds match the retained statuses, exact scopes and formula bytes after ignoring only supervisory timeout values. There are 108 grounded comparisons per seed, from six cases with three actual formulas each over six assignments. The finite number of witnesses shown for each query is scoped to that carrier. The [Lean model](SMT-SHARED-STATE-COMBINATION-01/Consistency.lean) proves that the shared conflicting predicates are incompatible on arbitrary mathematical integers and gives independent models for the individual and relaxed formulations. All five statements are [axiom-free](SMT-SHARED-STATE-COMBINATION-01/lean-axioms.txt). This is an abstract relation proof. It relies on the separate source and solver-transport comparisons for applicability to each observed Toolchain decision.

## Limitations and decision boundary

The experiment qualifies shared scalar field interpretation for the selected typed embedded composition and checks two required refusal paths. It leaves general theory combinations, proof certificates for composition, aggregate construction correspondence, and portable process-cancellation policy open. The resource limiter is a disposable test launcher and changes no production entry point. The report and exact typed/transport receipts preserve the running trust boundary rather than assigning independent proof status to solver verdicts. No timing data were collected. The case table and diagram carry the categorical observations.

## Reproduction and draft impact

**Fixture:** [Canonical bodies](SMT-SHARED-STATE-COMBINATION-01/bodies.json), [typed authoring operations and wire, seed 37](SMT-SHARED-STATE-COMBINATION-01/evidence-37.json), [seed 91](SMT-SHARED-STATE-COMBINATION-01/evidence-91.json) and [grounded result ledger](SMT-SHARED-STATE-COMBINATION-01/grounded.json).

**Tool versions:** CPython 3.12.14, Z3 4.13.3, the ordinary Toolchain server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and Lean 4.36.0 (`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`) on Linux x86-64. Prepared server and actual solver hashes are stored in the receipts.

**Expected output:** Two ordinary positive publications and no publication for the sort error, conflict, undecided combination or either nested constructor. The six exact comparison rows each replay three formulas across the six-value carrier. Lean checks five exact propositions.

```sh
study=research/formal-verification/RT-33/SMT-SHARED-STATE-COMBINATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$Z3" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json" "$Z3" "$out/grounded.json"
cmp "$study/grounded.json" "$out/grounded.json"
"$LEAN_436" -DwarningAsError=true "$study/Consistency.lean" > "$out/axioms.txt"
cmp "$study/lean-axioms.txt" "$out/axioms.txt"
```

The diagram was checked against the ordinary reports and captured request order. Hosted rendering and independent human review remain pending. No production or verification gate changes. This result adds one maintained shared consistency discriminator while c4 remains open for other registered theory combinations.
