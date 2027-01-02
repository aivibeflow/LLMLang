# RT-07 — Certificate replay and proof trust boundaries

PLAN §§2.2–2.3 require separate evidence for solver status, certificate checking and source-level conclusions. This run compares two exact cvc5 CPC certificates, a restricted Lean arithmetic checker and the archived compiled Logos verdict theorem. **CPC** is cvc5's proof output format in this experiment. A **native computation axiom** is a Lean declaration generated here by `native_decide` whose result is assumed by the kernel. The distinction matters when LLMLang chooses which verification claims can satisfy a policy that admits only standard Lean axioms.

```mermaid
flowchart LR
    Q["Exact typed query"] --> S["cvc5 status and CPC bytes"]
    S --> P["Parse and bind assumptions"]
    P --> C["Run the Logos checker"]
    Q --> A["Translate to restricted affine branches"]
    A --> K["Check branch coverage and weight proof in Lean"]
    C --> L["Source conclusion requires checker soundness"]
    N["Transitive native assumptions in pinned verdict proof"] --> L
```

The CPC run checks the supplied bytes and their binding. The restricted route reaches an arithmetic conclusion relative to its own bounded translation. The archived Logos theorem connects the checker to source conclusions under its recorded assumptions.

## Fresh bounded replays

Both exact CPC proofs and all seven expected output files reproduce byte for byte using Lean 4.36.0, cvc5 1.4.2 and the exact Logos dependency. The standalone restricted arithmetic ledger also reproduces byte for byte. Its 18 checked statements use only `propext`, `Classical.choice` and `Quot.sound`. It refutes two pinned queries and a weighted contradiction. It returns unknown on the satisfiable branch control and the integer-only equation `2*x = 1`, which the finite checker cannot refute through a positive weighted sum alone. [Exact CPC study](../PROOF-OBLIGATION-BENCHMARK/SYMBOLIC-CPC-CERTIFICATES.md) · [Restricted checker](RT-07-RESTRICTED-AFFINE-CERTIFICATES-2026-11-25.md)

| CPC control | Observed disposition |
| --- | --- |
| Two well-formed certificates with their exact assertions | Both produce the source-bound checker verdict `correct`. |
| Well-formed proof supplied to a different assertion | Refused at source assumption binding. |
| Standalone satisfiable result | Refused before certificate checking. |
| Source uses a solver declaration omitted by its certificate | Refused by the declaration-use check. |
| Missing final command-list delimiter | Refused at byte offset 33,353. |
| Well-formed command list with the final proof step deleted | Logos returns `incorrect`. |
| Well-formed proof with its final conclusion flipped to true | Logos returns `incorrect`. |

The new cases alter the exact archived absolute-value proof in one way each. The [observations](CERTIFICATE-TRUST-REPLAY-01/evidence.json) preserve the corresponding byte hashes and exact diagnostics. Returning `incorrect` after parsing is different from a parse or binding failure.

## Archived verdict proof and policy

The [original compiled verdict audit](RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md) has 2,118 distinct native axiom names, in addition to the three standard axioms. The archive inventory maps those names to 194 modules in the original pinned source checkout; the largest group has 601 names in `Cpc.Proofs.Rules.Bool_not_ite_elim`. This counts transitive premises of the full proof, with no attribution of particular premises to either of the two replayed queries. The model-witness axiom is already in the full verdict set.

| Policy | Native premises outside policy for model witness | Native premises outside policy for full verdict |
| --- | ---: | ---: |
| Standard Lean axioms | 1 | 2,118 |
| Standard axioms and the exact model-witness native axiom | 0 | 2,117 |
| Standard axioms and the exact pinned native set | 0 | 0 |

The full verdict and both LLMLang source-level corollaries depend on the same archived native set. Withholding it leaves those proof routes inadmissible under a standard-only policy. It does not change the runtime computation that returned `correct` in the CPC tests. For the stated affine subset, use an independently checked certificate and require complete checked branch coverage. The restricted Lean proofs cover generated formulas. General frontend and SMT-LIB parser correspondence, wider theories and an operational trust decision remain open. Record an unresolved result when a policy disallows a needed premise and no admitted proof route establishes the claim.

The fresh full upstream build is separate. In this bounded run only the original compiled audit is used for the native inventory. Module hash checks bind that inventory to the pinned sources. They do not regenerate proof artifacts.

## Reproduction

Use CPython 3.12.14. Prepare the Lean 4.36.0 binding in a scratch copy of `research/PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding` via `lake update --keep-toolchain` and `lake build --fail-fast LLMLangLogosBinding`. Use cvc5 1.4.2 commit `282d5e0` and an unmodified checkout of Logos `cf18742973861b3718d04c5f25775448098ff474`. The [runner](CERTIFICATE-TRUST-REPLAY-01/run.py) checks exact outputs and runs the separate affine proof generator. The full build procedure remains in the original verdict audit and requires Lean 4.34.0 and the pinned Mathlib revision.

```sh
fixture=research/formal-verification/RT-07/CERTIFICATE-TRUST-REPLAY-01
python3 -B "$fixture/run.py" --cpc-workspace /path/to/compiled/binding \
  --logos-checkout /path/to/pinned/logos --lake /path/to/lean-4.36.0/bin/lake \
  --lean /path/to/lean-4.36.0/bin/lean --cvc5 /path/to/cvc5 > certificate-trust.json
cmp "$fixture/evidence.json" certificate-trust.json
```

The Mermaid flow was checked against the proof entry points. GitHub rendering remains unverified.
