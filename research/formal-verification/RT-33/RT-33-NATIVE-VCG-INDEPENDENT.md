# RT-33 — Independent kernel replay of typed scalar SMT queries

**Status:** Scoped direct checker experiment for [VCG-06](../../../PLAN.md#27-native-verification-ir-and-certified-vcg).

The [direct adapter study](RT-33-NATIVE-VCG-DIRECT-SMT.md) sends exact typed scalar formulas to Z3 and cvc5. A search verdict answers a transported query, so a checker must bind the accepted proposition to the original typed formula, inclusive domain, and polarity. This follow-up asks whether the exact same selected inputs can be rederived without trusting either engine's proof or the renderer's claim about the bytes.

An independent parser admits one QF_LIA declaration, two Boolean assertions, and one `check-sat`. It reconstructs the typed query and rejects any mismatch with the frozen domain and formula. Supported term forms include integer literals, one symbol, addition, typed comparisons, Boolean connectives and an integer conditional. The parser checks operand sorts and arity independently of the original emitter. It translates the parsed assertions into a conjunction in Lean with a universally quantified integer where appropriate. Each UNSAT check uses a theorem that no integer satisfies the exact conjunction. Each SAT check is a separate closed theorem for the raw integer returned by one of the engines.

```mermaid
flowchart LR
    T["Pinned typed query and domain"] --> B["Check reconstructed domain and formula"]
    W["Exact emitted SMT-LIB bytes"] --> D["Independent restricted parser"]
    D --> B
    B --> L["Emit the reconstructed Lean proposition"]
    V["Returned SAT integer or UNSAT disposition"] --> L
    L --> K["Kernel-check witness or re-derived refutation"]
    M["Changed scope, polarity, or alleged witness"] --> X["Refuse changed binding or failed proof"]
    B --> X
    K --> X
```

The typed envelope and transported query are compared before proof checking. The search outcome chooses an obligation shape and supplies, at most, a candidate integer. Lean checks the resulting statement. The comparison records the query and theorem identities apart from the fact that the original solver reported a result.

## Results

All 23 exact envelopes match the independently parsed wire. Lean verifies 12 universal refutations and 22 concrete SAT witness theorems. The proofs of the refutations use arithmetic normalization and the existing `omega` tactic, with case analysis on integer conditionals where needed. The witness proofs use computation with `decide`. None uses a solver proof as a premise. The refutations report only the standard axioms listed in the [receipt](NATIVE-VCG-INDEPENDENT-01/evidence.json), and the closed witness theorems are axiom-free.

| Seeded control | Checked refusal |
| --- | --- |
| Tighten the upper input boundary | The parsed domain differs from the bound typed scope. |
| Reverse the published formula polarity | The parsed Boolean tree differs even though its syntax remains well formed. |
| Insert an additional assertion | The exact input shape rejects the changed assumption set. |
| Compare the integer parameter with a Boolean | The parser rejects the comparison as ill sorted. |
| Treat the archived missing-overflow SAT query as universally UNSAT | Lean refuses the refutation. |
| Submit zero as the missing-overflow witness | Lean refuses the closed statement about that witness. |

For LLMLang, this route shows how a narrow independent checker can consume the actual transport artifact rather than rely on a backend's assertion that it checked the intended obligation. A model-only check can miss a changed bound, and a solver-certificate checker must still validate the formula it consumes. Re-derivation is an alternative for this small arithmetic cohort. Larger theories or models may need independently checked external certificates or different trusted foundations. This result trusts the restricted Python decoder and the mapping from its AST to Lean statements. It checks the resulting propositions in the kernel. It does not prove that mapping for general SMT-LIB, adopt production admission policy, or certify broader source-to-query translation.

The [scoped reuse follow-up](RT-33-NATIVE-VCG-REUSE.md) compares exact receipt and weak cache keys against independently regenerated Lean checks.

## Reproduction

Use Lean 4.36.0 and CPython 3.12.14. The [runner](NATIVE-VCG-INDEPENDENT-01/check.py) checks the direct-query receipt at `d9d760fdedca3eae745b0fc0c950a2a18bcf9698`. The [evidence](NATIVE-VCG-INDEPENDENT-01/evidence.json) contains the exact generated Lean source, theorem identities and axiom reports, changed wires, and failed-proof identities.

```sh
fixture=research/formal-verification/RT-33/NATIVE-VCG-INDEPENDENT-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$LEAN" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both hash seeds produced byte-identical receipts. The diagram was checked against the binding and proof paths. Hosted rendering and independent human review remain pending.
