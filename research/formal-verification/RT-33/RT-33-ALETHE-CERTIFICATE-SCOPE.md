# RT-33 — Alethe closure on a pinned scalar verification cohort

**Status:** Bounded external-format study for [SMT-04 and SMT-09–12](../../../plan-smt.md#a-research-and-formalization). No native checker implementation or format selection.

The [direct scalar study](RT-33-NATIVE-VCG-DIRECT-SMT.md) records 12 UNSAT queries on exact signed arithmetic coverage, overlap, and result conditions. A [separate kernel replay](RT-33-NATIVE-VCG-INDEPENDENT.md) re-derived each proposition in Lean. This follow-up asks whether a standard external certificate route can close those same queries without supplying trust steps or a rewrite-rule database. Alethe is a certificate syntax used here by cvc5 and checked by Carcara. The checker's `holey` result means at least one proof step was left unjustified, even when its process exits successfully.

The exact query bytes, signed domain and formula are frozen inputs. The experiment uses cvc5 1.4.2 (commit `282d5e0c84baf49c780704c532f87ba66d8b513d`) and the released Carcara 1.2.0 asset at SHA-256 `37fa4204911ea77c9a450fd4585cf9c434fc479b4b7cb572fae496102e6c9773` (tag commit `5cf6733639f1e80d5192d574da5b259548a01544`). It compares four exporter configurations and records the exact certificates after removing only the solver's outer line wrapper. The checker receives the associated SMT-LIB problem with no extra rewrite database or rule-waiver options. [Carcara rule database documentation](https://github.com/ufmg-smite/carcara/blob/5cf6733639f1e80d5192d574da5b259548a01544/docs/src/checking/rare.md).

```mermaid
flowchart LR
    Q["Exact archived UNSAT query"] --> S["cvc5 searches and emits Alethe"]
    Q --> B["Bind each proof to the exact problem"]
    S --> B
    B --> C["Carcara check"]
    C --> V["Valid closed proof"]
    C --> H["Holey or invalid: closure unavailable"]
    Q --> L["Separate Lean re-derivation"]
```

The external check branch and the Lean branch have distinct trust boundaries. Each exporter still emits an UNSAT search result for the exact input. Only a successful and closed external check counts as checked evidence on the Alethe branch.

| cvc5 exporter mode | Queries | Closed by Carcara | Holey | Invalid |
| --- | ---: | ---: | ---: | ---: |
| Macro | 12 | 0 | 10 | 2 |
| Theory rewrite | 12 | 0 | 10 | 2 |
| DSL rewrite | 12 | 0 | 0 | 12 |
| Macro with proof-printer trust disabled | 12 | 0 | 10 | 2 |

Each macro-style mode contains 290 explicit hole steps across the twelve artifacts, including untranslated rewrites. For two queries the checker instead stops on a missing `ite-eq` rewrite. The DSL mode removes explicit holes in these exports, but the checker stops on missing rewrite rules such as `arith-elim-lt` and `arith-elim-leq`. Disabling the proof printer's trust option does not remove the untranslated-rewrite holes for this cohort. The proof producer alone therefore cannot supply the closure disposition.

A simple equality contradiction produces one valid closed positive control. Reusing its proof for another UNSAT formula, deleting its final empty clause, and damaging its syntax all return invalid. Substituting an explicit hole returns `holey` with exit zero. The evidence gate rejects that result. The artifacts and diagnostic records distinguish unavailable rewrite declarations from an alleged counterexample to the checked scalar formulas.

For LLMLang's candidate verifier, the measured route can perform useful cross-tool evidence checks while treating unresolved Alethe steps as open. Reviewing and admitting an exact `.rare` rule set would be a separate experiment with an additional trusted premise or proof requirement. The available independent Lean re-derivations cover these exact formulas under their own parser and semantics assumptions. A separate external certificate format comparison, accepted native-checker subset, artifact correspondence, and production admission remain open.

## Reproduction

Use CPython 3.12.14, cvc5 1.4.2 and the [checked Carcara release asset](https://github.com/ufmg-smite/carcara/releases/tag/carcara-1.2.0). The [runner](ALETHE-CERTIFICATE-SCOPE-01/check.py) pins the direct and independent predecessor receipts at `208bb117566dd93da2ed18a44babcc5f14e26082`. The [receipt](ALETHE-CERTIFICATE-SCOPE-01/evidence.json) records every disposition, modeled input and exact digest. The [gzip JSON archive](ALETHE-CERTIFICATE-SCOPE-01/proofs.json.gz) contains 70 exact problem or proof files keyed by filename, including all 48 external proof exports and the controls. Each process has a 30-second limit. No timings are reported.

```sh
fixture=research/formal-verification/RT-33/ALETHE-CERTIFICATE-SCOPE-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$CVC5" "$CARCARA" \
        --proof-archive "$out/proofs-$seed.json.gz" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
    cmp "$fixture/proofs.json.gz" "$out/proofs-$seed.json.gz" || exit
done
```

Both seeds reproduced byte-identical receipts and archives. The diagram was checked against the two evidence routes. Hosted rendering was not tested.
