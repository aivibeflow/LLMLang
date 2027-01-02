# RT-00 verification architecture notes across research companions

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) asks whether translations and historical reports communicate the same scope and decision authority. The [prior parity review](RT-00-BILINGUAL-COMPANION-PARITY-2026-12-18.md) examined three same-stem pairs and an unpaired Russian coverage matrix at `9176a0144c43833b77511af6c1c71bdcea6d6797`. An [English companion](RT-00-VERIFICATION-COVERAGE-COMPANION.md) was subsequently published for that matrix. This follow-up checks all four named pairs at `48317019735999b60ed4e4de3ca2b6763a0c43b6` for the recent architecture decisions and preserves their earlier evidence texts.

```mermaid
flowchart LR
  Archive["Earlier companion and matrix evidence"] --> Compare["Read the present pairs against the exact archived sources"]
  Authority["Accepted ADR-082 and ADR-083"] --> Compare
  Compare --> Notes["Add or align current architecture notes"]
  Notes --> Preserve["Verify historical bodies and rerun the original matrix audit"]
```

The target rules are [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) for native typed verification and gated migration, and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) for the strategic checker and solver, with continued eligibility of direct external SMT. Both ADRs are Accepted at the audit pin. The comparison asks whether a reader following either companion can identify those target rules while reading the historical analysis.

| Pair | Observation and treatment |
| --- | --- |
| Language concept | The English backend section explains both decisions. The Russian companion had a note for ADR-082. The additional English note names ADR-083 and preserves the direct SMT boundary. |
| Formal verification overview | The English overview added separate typed VCG and checker sections. The Russian companion already points readers to the English overview for the current core. Its new note includes the strategic solver/checker goal and external evidence route. |
| Historical verification coverage matrix | The two tables previously retained the historical Boogie and Z3 first-profile wording. Only the Russian matrix had a prominent current-architecture boundary. The edited editions share the same note naming both ADRs and the legacy migration/comparison route. |
| Feasibility summary | Both editions are byte-identical to their corresponding earlier artifacts. The summaries characterize feasibility at their original scope, and the earlier bilingual findings apply. |

The [checker](COMPANION-ARCHITECTURE-01/check.py) independently verifies the eight pre-edit blob identities and requires every reviewed file to match its previous bytes after reversing only the named note edits. It checks both accepted ADR records and the added relative link targets. It also replays the [historical matrix audit](RT-00-VERIFICATION-COVERAGE-COMPANION.md), now reading the original Russian and published English files from their exact snapshots. The original receipt reproduces byte-for-byte. This verifies both archival access and the current architecture references. It leaves the previously recorded differences in substantive translation, including the missing concept section, visible in the earlier parity review.

## Reproduction

Use Git 2.56.1 and CPython 3.12.14 with the two pinned baselines available. The [receipt](COMPANION-ARCHITECTURE-01/evidence.json) records the exact historical and edited identities and the rerun digest. Both hash seeds reproduce the receipt. The diagram was compared with the checked paths. Hosted rendering was outside local validation.

```sh
study=research/research-management/RT-00/COMPANION-ARCHITECTURE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/architecture-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/architecture-$seed.json" || exit 1
done
```
