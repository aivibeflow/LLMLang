# RT-07 — Compose and audit the pinned Logos verdict proof

All 614 batches of the pinned Logos rule build complete, and Lean checks the upstream verdict theorem composed with the LLMLang source theorem. The compiled source-level claims inherit the upstream native computation axioms. A build and successful composition identify that trust boundary.

## Question and exact boundary

The [previous source composition](RT-07-LOGOS-SOURCE-REFUTATION-COMPOSITION-2026-11-24.md) assumes the semantic soundness of the Logos verdict for the actual parsed assumptions. This study supplies that premise using the real `correct___logos_verdict` theorem from the unchanged upstream checkout. It builds both proof layers in Lean 4.34.0. It checks one variant given a well-formed base model and another that uses the original upstream `model_wf_nonvacuous` to obtain a base model.

Both source conclusions require successful compilation of the supported relational query, a source-bound checked certificate for the exact decoded envelope, and successful valuation construction from the parser table. Under these premises, any admitted concrete input pair yields observations, and different selected input values imply equal observations. The claim is restricted to the existing typed source fragment, binding check and observation contract. It uses the actual pinned evaluator and verifier proof. It does not establish that an arbitrary solver answer establishes source independence.

```mermaid
flowchart LR
    B["Exact source envelope and CPC parser binding"] --> S["Source observation composition"]
    V["Valuation table validation and base model"] --> S
    L["Pinned Logos rule proof and Cpc.ApiCorrect"] --> S
    W["Pinned Nonvacuity module and original model witness"] --> V
    S --> C["Equal observations for admitted pairs with different selected inputs"]
    L --> A["Collect transitive axiom names"]
    S --> A
```

## Build and results

The replay uses Logos `cf18742973861b3718d04c5f25775448098ff474`, Mathlib `5ed2965256430c3649e86755f9576b54eca72435` and Lean `293d5d0c0c3f3dded4688b3ccd6a33939ac5102b`. The initial two-worker rule build hit the execution cgroup's memory limit. The completed run uses single-rule batches and one Lean worker. The original build record identifies the logs and built proof artifact by digest. Runtime compilation and proof checking use the original dependency source. [Upstream pinned API proof](https://github.com/cvc5/logos/blob/cf18742973861b3718d04c5f25775448098ff474/Cpc/ApiCorrect.lean) · [Build record](LOGOS-VERDICT-PROOF-01/build-provenance.json)

| Lean theorem | Standard axioms | Native computation axioms | Total |
| --- | ---: | ---: | ---: |
| `correct___logos_verdict` | 3 | 2,118 | 2,121 |
| `correct___logos_check_proof` | 3 | 2,118 | 2,121 |
| `Smtm.model_wf_nonvacuous` | 3 | 1 | 4 |
| `pinnedVerdict_noDependence_withBase` | 3 | 2,118 | 2,121 |
| `pinnedVerdict_noDependence` | 3 | 2,118 | 2,121 |

The names come from `Lean.collectAxioms` as complete constant names. This matters because Lean's display can shorten differently scoped private constants to the same string. Each number counts distinct transitive axiom constants per theorem, and the standard three are `propext`, `Classical.choice`, and `Quot.sound`. All other collected names are pinned `native_decide` declarations. No `sorryAx` is present. The upstream verdict, upstream proof checker, and both LLMLang statements have identical axiom sets. The original model witness's single native axiom is already present in the upstream verdict set.

## Resumed build and restricted comparison

A Linux x86-64 rebuild resumed the pinned Lake cache, completed all 614 single-target rule batches, and completed the 1,900-job target build of `Cpc.ApiCorrect`. The resulting `Cpc.ApiCorrect.olean` has the same SHA-256 as the original build record. This is a resumed build with cached prerequisites. The first standalone source replay then failed because `Cpc.Proofs.TypePreservation.Nonvacuity` was absent. It is imported by the LLMLang model-extension module. Compiling that additional pinned target fixed the replay. The complete-build path now requests both verification modules, and the cached replay checks both before compiling the source composition.

The subsequent Lean axiom audit reproduces the complete original receipt byte for byte. The four verdict and source conclusions retain exactly the same 2,118 native computation axiom names alongside the three standard axioms. The original model witness has one native computation axiom and it remains a member of that set. The [build receipt](LOGOS-VERDICT-PROOF-01/rebuild-evidence.json) records the two proof module digests, the completed batch roster and the normalized theorem identities.

The [restricted affine certificate replay](RT-07-RESTRICTED-AFFINE-CERTIFICATES-2026-11-25.md) independently reproduces its five archived query results and all 18 Lean statements. Three queries have checked refutations. The partial-branch and integer-only controls both return `UNKNOWN` in the restricted checker. The complete restricted certificate proof reports only the three standard axioms. This comparison supports recording the native trust decision explicitly and selecting the restricted checker when its exact arithmetic fragment supplies a full certificate. The comparison covers the five pinned queries and does not establish a replacement for the full CPC rule set.

## Implications for the implementation choice

There are two distinct evidence boundaries. Runtime checking rejects wrong certificates and binds checked certificates to the exact source query. The formal implication uses the Logos proof relative to its transitive axioms. Lean verifies terms relative to those assumptions. Accepting this verifier requires a documented trust decision for the upstream native computation path or a proof revision whose dependencies satisfy the chosen policy.

The [isolated `rfl` model witness](RT-07-LOGOS-KERNEL-MODEL-WITNESS-2026-11-24.md) independently removes a native assumption from model existence. Replacing only the LLMLang composition's witness leaves the clean pinned verdict's identical 2,118 native axioms in scope. Reducing that larger boundary needs a separate upstream rebuild or a checked proof restricted to the admitted rules. This study does not select a policy, characterize every axiom's computation, or cover a wider source grammar, arbitrary proof encodings or independent review.

## Reproduce

Use CPython 3.12.14 and Lean 4.34.0, with a clean local checkout of the pinned Logos revision. Supply `--complete-build` for a fresh upstream proof build. The default mode reuses the exact Lake build of both proof targets and reruns the source composition and audit. The ledger stores every exact native axiom name and a digest for each theorem's full set.

```sh
fixture=research/formal-verification/RT-07/LOGOS-VERDICT-PROOF-01
raw=$(mktemp)
normalized=$(mktemp)
python3 -B "$fixture/replay.py" --checkout /path/to/logos > "$raw"
python3 "$fixture/audit.py" "$raw" > "$normalized"
cmp "$fixture/evidence.json" "$normalized"
python3 "$fixture/chart.py"
```

To derive a build receipt for a resumed recheck, redirect the rule batch build and the `Cpc.ApiCorrect` build to one log and build `Cpc.Proofs.TypePreservation.Nonvacuity` into a second log. Use the pinned checkout and one worker. Build job counts, cache reuse, log digests and artifact digests are observations from that run. Compare the normalized axiom receipt against the original. Run the restricted arithmetic checker using the command in its linked report.

```sh
(
  cd "$LOGOS_CHECKOUT"
  export LEAN_NUM_THREADS=1
  bash scripts/build-all-cpc-rules.sh --batch-size 1 -j1
  lake -d verification --verbose --no-ansi build Cpc.ApiCorrect
) > "$build_log"
(
  cd "$LOGOS_CHECKOUT"
  export LEAN_NUM_THREADS=1
  bash scripts/build.sh Cpc.Proofs.TypePreservation.Nonvacuity --verbose --no-ansi
) > "$nonvacuity_log"
python3 -B "$fixture/replay.py" --checkout "$LOGOS_CHECKOUT" > "$raw"
python3 -B "$fixture/rebuild_receipt.py" "$LOGOS_CHECKOUT" "$build_log" \
  "$nonvacuity_log" "$raw" "$affine_receipt" > "$build_receipt"
```

The existing proof diagram now names the second verification module. Its edges were inspected against the source imports and replay sequence. Hosted Mermaid rendering was not exercised.

[Lean proof and axiom command](LOGOS-VERDICT-PROOF-01/CheckedVerdict.lean) · [Replay](LOGOS-VERDICT-PROOF-01/replay.py) · [Exact axiom ledger](LOGOS-VERDICT-PROOF-01/evidence.json)
