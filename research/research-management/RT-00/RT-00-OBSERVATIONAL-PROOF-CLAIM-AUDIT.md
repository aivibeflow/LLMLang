# RT-00 claim audit: observations, composition and stored proof boundaries

**Study:** `corpus-claim-evidence/c3,c4`. **Checkpoint:** `177bc554cf9553ba13c4c1878bf10200becc8f9f`. **Scope:** 33 exact direct RT-07 and RT-32 reports; [preregistered](OBSERVATIONAL-PROOF-CLAIM-AUDIT-01/preregister.json) at `7fd59fb188fdc7e7653600927095f7aae0fd5839). This advances only the named stratum.

## What was independently reproduced

| Question | New check | Boundary |
| --- | --- | --- |
| Does the executable state/Result entry preserve full observations? | Freshly executed the exact pinned Python entry on 8,210 serialized inputs. A separate stack evaluator, not the prior transformer, agreed on exact outcome, final cell and ordered trace. No-op and write/restore give the same scalar result and cell, but distinguishable histories. Separately re-paired the 588 archived lazy/eager observations: 37 of 294 pairs had the same result and cell but different traces. | Small closed fixture grammar, not LLVM or full-language correctness. Fresh admitted inputs only, not a new malformed-input experiment. |
| What disappears when observations are projected? | Independent graph reachability matched the full archive digest over 32,768 graphs, 98,304 start observations and 786,432 goal judgments per mode. In a separate 262,144-pair check, terminal-only projection admitted 47,628 replacements excluded by explicit outcomes. Of 65,536 joint observation comparisons, separate tag and trace margins gave 20,912 false refinements. | Unrestricted finite transition graphs and selected observation alphabets, not real scheduler fairness or equivalence under arbitrary context. |
| What establishes composition rather than vacuity? | Reconstructed 32,768 prefix/suffix combinations: 13,719 uncovered pairs still have a nonempty result; 2,401 empty results vacuously satisfy no-error. Recomputed 4,096 adequacy pairs, 972 concrete sequential refinements and 12,288 exact closure cases. Closure needs receipts for reachable premises, not just checked immediate nodes: local-only gives 2,577 false admissions and exact closure closes 879. | Bounded spec/graph models; a well-formed receipt graph does not show who checked its proofs or supply source-to-model correspondence. |
| What exactly is supported by Lean evidence? | Compared 15 exact Lean source→receipt SHA-256 identities; independently reconstructed all 16 archived countdown values and ordered traces from exact fuel/input points. Reacquired the original [warning-as-error Lean job transcript](https://github.com/aivibeflow/LLMLang/actions/runs/45264153180/job/138006488633) for the three standalone rewrite claims. It identifies Lean 4.36.0, frozen proof source `ff1295c1769bfe8546c4b63590c9f607349215ee`, and the per-claim lists `propext`, `Classical.choice`, `Quot.sound`. The earlier [dedicated replay report](RT-00-QUALITY-RULES-PINNED-LEAN-PROOF-2026-11-23.md) remains prior evidence. | No local Lean installed and no new kernel invocation. Exact source bytes and transcript custody are not a new proof. Per-claim trust lists and declared theorem context still matter, even for same printed theorem type. |

## Known open groups

The [ledger](OBSERVATIONAL-PROOF-CLAIM-AUDIT-01/claims.json) contains 66 claim groups: two fresh executable; nine independent finite; 32 archived artifacts; 16 scoped archive/source reviews; one original historical native checker transcript; six explicit open boundary groups. These six have separate remaining checks:

- **OP-06:** Exercise a maintained provider that binds every returned field to its retained environmental generation, separate from value equality.
- **OP-22:** Supply and justify an actual fairness premise before transferring may-return to a must-return conclusion.
- **OP-26:** Connect the exact rewrite theorem to a source/lowering/target observation relation; the standalone typed expression theorem does not prove production compilation.
- **OP-30:** Measure exact production proof admission under strict placeholder/explicit-premise checks, not ordinary module import alone.
- **OP-64:** Establish maintained source-to-observation and artifact correspondence for the exact proof dependency edges, not just closure over receipt metadata.
- **OP-66:** Reconcile the maintained scheduler and native cancellation phases with observations of actual resource release under the asserted policy.

The ledger also lists the other 95 direct Markdown paths in these two pinned directories and their exact blobs. These are outside this tranche, not evidence of no prior audits. No protected inputs, native VCG excursions, or seL4, RT-14 or SGLang experiments enter this observation set.

## Reproduction

```sh
d=research/research-management/RT-00/OBSERVATIONAL-PROOF-CLAIM-AUDIT-01
PYTHONHASHSEED=37 PYTHONDONTWRITEBYTECODE=1 python3 -B "$d/audit.py" . "$d/claims.json" "$d/original-lean-log.json"
```

Run against exact matching Git blobs. CPython 3.12.16 produced identical [independent receipts](OBSERVATIONAL-PROOF-CLAIM-AUDIT-01/evidence.json) at seeds 37 and 91. The checker refuses an omitted finite subject, incorrect claim coordinate, changed historical axiom, unsupported promotion to fresh Lean, and equal-value but differing ordered trace. The result is research evidence only; corpus c3/c4 and the above production boundaries remain open.
