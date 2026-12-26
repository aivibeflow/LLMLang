# RT-33 independent kernel replay for an affine checker artifact

[SMT-38 and SMT-40](../../../plan-smt.md#e-integration-independence-and-certification) ask how checked theorems and artifact identities contribute to an independently justified bootstrap. The [frozen cohort](RT-33-SMT-EXACT-COHORT.md) separates trusted solver statuses, checked propositions and open artifact correspondence. The [scalar checker dependency graph](RT-33-VCG-CHECKER-PDG.md) records trust premises from an earlier executable observation. This study moves one claim through an actual serialized Lean module and export to the independent Rust checker Nanoda. It uses an axiom that represents an unqualified checker report as a negative control.

## One query and three theorem roots

The fixture reuses the exact ordered `direct` case from the [linear certificate receipt](LINEAR-CERTIFICATE-BINDING-01/evidence.json). It interprets the rows as `x ≤ 1`, `y ≤ 2` and `−x − y ≤ −4`. These imply both `x + y ≤ 3` and `x + y ≥ 4`. The stored subject has context `base`, satisfiability polarity and the ordered coefficients `[[1,0,1],[0,1,2],[-1,-1,-4]]`. Its certificate supplies the nonnegative weights `[1,1,1]`, whose sum cancels both variables and yields the bound `0 ≤ −1`. The [checker implementation](https://github.com/aivibeflow/LLMLang/blob/9681fe4440fd0113485a8b3e98f682af66f91681/research/formal-verification/RT-33/LINEAR-CERTIFICATE-BINDING-01/LinearCertificate.lean) interprets rational inputs by integer numerators and one positive denominator.

The [qualification module](SMT-KERNEL-EXPORT-RECHECK-01/Qualification.lean) states one refutation three ways. `Qualification.checked` uses the prior soundness theorem and a kernel-reduced certificate check. `Qualification.direct` proves the arithmetic contradiction from the ordered premises using integer reasoning. `Qualification.reported` supplies the very same checker verdict as a declared axiom, then invokes the same soundness theorem. This last theorem intentionally represents a boundary failure where a checker result is asserted as trusted input without qualifying its provenance. The mathematical conclusion is identical for all three routes. Only their evidence obligations differ.

```mermaid
flowchart LR
  Query[Exact affine query and certificate] --> Build[Compile pinned checker and fixture]
  Build --> Olean[Digest-pinned Lean modules]
  Olean --> Native[Lean serialized replay]
  Olean --> Export[Export one named theorem and its closure]
  Export --> Inventory[Read actual exported axiom declarations]
  Export --> External[Nanoda applies its independent type checker]
  Inventory --> Policy[Require exact root and declared axiom set]
  External --> Policy
  Policy --> Strict[Checked and direct roots pass]
  Policy --> Refused[Asserted checker report is refused]
```

The module replay preserves an ordinary Lean environment with its declared axioms. The selected export then supplies exactly one theorem's dependency closure to the second checker. The separate declaration inventory records which axioms the second checker was asked to admit.

## Artifact observations

The runner rebuilt the prior checker and qualification modules with Lean 4.36.0. It records each source digest, exact `.olean` size and hash, and four tool hashes. [LeanChecker](https://github.com/leanprover/lean4/blob/611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9/src/LeanChecker.lean) replayed both compiled modules in Lean's own kernel. The second module replay succeeds with all three roots, including the theorem using the declared axiom. This is expected typechecking under that environment's assumptions.

The bundled `leanexport` version 3.1.0 emitted each selected theorem and its transitive closure. The runner reads the emitted theorem name and axiom records and compares the inventoried set with the Lean `#print axioms` reports and the expected named-root inventory. The independent [Nanoda checker](https://docs.rs/nanoda_lib/0.4.17/nanoda_lib/) consumes the exact export bytes with its Nat and String extensions enabled. The normal qualification configuration permits `Classical.choice`, `Quot.sound` and `propext`, with any extra exported axiom treated as an error. A second configuration removes `Quot.sound`.

| Export root or policy variation | Actual exported axioms | Observed Nanoda result |
| --- | --- | --- |
| `Qualification.checked` | `Classical.choice`, `Quot.sound`, `propext` | Exit 0. 1,992 declarations checked with no typechecker errors. |
| `Qualification.direct` | `Quot.sound`, `propext` | Exit 0. 1,508 declarations checked with no typechecker errors. |
| `Qualification.reported` | The three permitted axioms plus `Qualification.checkerReport` | Exit 1 before qualification, naming the unpermitted checker-report axiom. |
| `Qualification.checked` with `Quot.sound` removed from policy | Unchanged export and hash | Exit 1, naming the unpermitted `Quot.sound` axiom. |

Both successful external replays also emit Nanoda's separate pretty-printer diagnostic `Unable to print axioms`. The recorded exits, strict configuration and direct inventory of export axiom records provide the evidence above.

## Remaining qualification boundary

Runtime source, typed query and artifact binding remain distinct outside this fixture. The run relies on Lean elaboration and export to preserve the intended theorem, on the runner to bind the known original query and inspect export names, and on Nanoda's compiled Rust program, its extensions and host runtime to recheck the terms. It identifies these binaries by hash and records the exported proof and axiom sets. Rebuilding Nanoda from a pinned audited compiler chain, proving the artifact handoff, connecting the result to a production LLMLang checker binary and qualifying an independently justified bootstrap remain open. This fixture checks actual proof acceptance, provenance-sensitive refusal, and two exact source-level proofs. The broader SMT-38–40 gates remain open.

## Reproduction

Use CPython 3.12.14 and a Linux x86-64 tool directory containing the exact `lean`, `leanchecker`, `leanexport` and `nanoda_bin` executables in the [machine receipt](SMT-KERNEL-EXPORT-RECHECK-01/evidence.json). The [runner](SMT-KERNEL-EXPORT-RECHECK-01/check.py) compiles the unchanged prior checker and qualification module in a temporary directory, and moves each export in memory. The largest selected export was 5,428,035 bytes. No elapsed time or resource metric is inferred from this fixed artifact comparison.

```sh
study=research/formal-verification/RT-33/SMT-KERNEL-EXPORT-RECHECK-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN_BIN" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The two runs produced byte-identical receipts, including both compiled module and three proof export digests. The diagram was compared with the replay paths. Hosted rendering was outside local validation.
