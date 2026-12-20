# RT-33 Alethe subproof scope and named discharge

[SMT-09, SMT-11 and SMT-12](../../../plan-smt.md#b-independently-certified-checker) ask how an external proof is admitted for an exact query and ordered assumptions. The [prior Alethe replay](RT-33-ALETHE-CERTIFICATE-SCOPE.md) checked a flat equality refutation and documented holes in a scalar cohort. The [Lean and Nanoda replay](RT-33-SMT-KERNEL-EXPORT-RECHECK.md) separately qualified one affine artifact under explicit axiom limits. This study introduces a Boolean Alethe proof with a scoped assumption. It checks both the underlying implication and the additional evidence required when an adapter records an explicit local-assumption identifier as provenance.

## Query and local proof

The [query](SMT-ALETHE-SUBPROOF-SCOPE-01/contract.smt2) asserts the policy `¬granted ∨ audited`, the fact `granted`, and the candidate failure `¬audited`, with both inputs interpreted as Booleans. The [hand-authored Alethe proof](SMT-ALETHE-SUBPROOF-SCOPE-01/contract.alethe) first expands the policy disjunction to a clause. Under an `anchor`, which opens a local proof block, it assumes `granted` with identifier `localGrant`. Resolution, which removes opposite literals from two premises, then gives the local unit literal `audited`. The closing `subproof` step exports `¬granted ∨ audited`. The negative guard in the exported clause records that the local conclusion depended on the local grant. Two outer resolution steps use the global grant and the negated audit to derive the empty clause.

```mermaid
flowchart LR
  P[Global policy clause] --> Inner[Open anchor and assume local grant]
  Inner --> Local[Local audit literal]
  Local --> Close[Close block and export guarded audit clause]
  Close --> Final[Resolve with global grant and negated audit]
  Final --> Empty[Empty clause]
  Inner --> Annotation[Check explicit named discharge for this fixture]
  Close --> Annotation
```

Outside the block the exported guarded clause is available and the local audit step's identifier is out of scope. The annotation check independently compares the name declared in the block with the name carried by the fixed closing-step annotation.

## Replay and controls

The [pinned Carcara rule source](https://github.com/ufmg-smite/carcara/blob/5cf6733639f1e80d5192d574da5b259548a01544/src/checker/rules/subproof.rs) checks the order of the current block's local assumptions against the negated prefix of the exported clause. It checks the suffix against the preceding local conclusion. Its [rule dispatch](https://github.com/ufmg-smite/carcara/blob/5cf6733639f1e80d5192d574da5b259548a01544/src/checker/mod.rs) supplies the current local assumptions directly. The experiment distinguishes that clause check from the annotation comparison required by this fixture's additional evidence profile.

| Case | Carcara 1.2.0 | Fixed fixture profile |
| --- | --- | --- |
| Original proof | Exit 0, `valid`. | The explicit discharge matches `localGrant`; accept. |
| Rename the local assumption, premise reference and discharge together. | Exit 0, `valid`. | The renamed annotation agrees and has a distinct proof hash; accept. |
| Name the global grant in the closing annotation. | Exit 0, `valid`. | The clause and local derivation are preserved. The named discharge mismatches the active local identifier; refuse. |
| Omit the closing annotation. | Exit 0, `valid`. | The guarded clause is preserved. Required named discharge evidence is absent; refuse. |
| Use the local audit step at outer scope. | Exit 1, `invalid`, undefined local step. | Refuse. |
| Omit the negative guard from the exported clause. | Exit 1, `invalid`, wrong clause length. | Refuse. |
| Remove the actual global grant and retain the certificate. | Exit 1, `invalid`, unmatched top-level assumption. | Refuse. |

Carcara's two annotation variants still carry the mathematically correct exported guard. A consumer can use Carcara's clause verdict for the scoped formula while separately verifying any required explicit discharge names. A general Alethe admission policy could derive a canonical discharge list from a validated local proof structure, or require the supplied annotation to match such a list. The tested profile requires the annotation for this authored fixture, with no broader claim about conformance of omitted annotations. A change in the actual exported guard or scope does alter the proof judgement and was refused.

The [Lean oracle](SMT-ALETHE-SUBPROOF-SCOPE-01/Scope.lean) separately proves the local implication, its discharged clause, and the exact full contradiction. It also supplies `granted = false`, `audited = false` as a concrete witness against carrying the full proof to the reduced query. Z3 reports UNSAT for the full query and SAT for the reduced query. Nanoda independently typechecks the two exported Lean roots, including 68 declarations for `exact_query` and 17 for `dropped_global_grant`. Lean reports only `propext` for the refutation and no axioms for the witness. The Nanoda receipt separately preserves its pretty-printer diagnostic `Unable to print axioms`. The cross-kernel check concerns the typed Boolean statements. Exact correspondence of the supplied fixture to these statements is manually reviewed in the artifacts. General correspondence from Alethe syntax through the Lean theorem and production policy remains open.

## Reproduction

Use CPython 3.12.14, Carcara 1.2.0, Z3 4.13.3 and a directory with the pinned Lean 4.36.0, leanexport and Nanoda 0.4.17 binaries. The [runner](SMT-ALETHE-SUBPROOF-SCOPE-01/check.py) records their hashes and versions, checks the fixed inputs, runs all seven Alethe cases and exports two compiled Lean declarations for second-kernel replay. The [receipt](SMT-ALETHE-SUBPROOF-SCOPE-01/evidence.json) preserves each exact input, proof, checker stdout and stderr, refusal, proof artifact digest and declared axiom audit.

```sh
study=research/formal-verification/RT-33/SMT-ALETHE-SUBPROOF-SCOPE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$CARCARA" "$Z3" "$LEAN_BIN" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

Both runs produced byte-identical receipts. The diagram was compared with the fixture and control flow. Hosted rendering was outside local validation. The fixed cases use no general search experiment or performance measurements.
