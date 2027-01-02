# RT-00 material claim census for the latest implementation reports

- **Registry study ID:** corpus-claim-evidence.
- **Local experiment ID:** rt-00-recent-implementation-claim-census.
- **Status:** Completed for five exact reports in the two-publication delta.
- **Decision status:** No decision requested.
- **Baseline:** 24ba4ca6322aafd5c279ce49121eb0be12edcd33.
- **Delta base:** 04f9aaac6050cefc3edf97aad24be4bf406362e8.
- **Evidence type:** Mixed. Exact source inspection, independent recomputation from raw observations and scoped executable replay.

## Problem and hypotheses

Can each material result of the latest two implementation publications be traced to an exact observation, reviewed assumption or project authority? Include every added first-party Markdown research report with basename starting RT- in the Git delta from the exact base to the exact baseline. Exclude research-management to avoid counting cross-study recapitulations as implementation evidence. Exclude added fixtures or generated artifacts as new report units, but include their exact evidence in the claim ledger. Review a claim if it changes a measured interpretation, mechanism applicability, evidence identity, failure boundary, or possible project decision. Administrative chronology and command examples are provenance rather than separate claims unless they change the validity of a result. Do not use structural warnings to limit inclusion.

## Completion criteria and evidence

| Criterion and observed test | Falsifier | Observed result | Evidence link and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| IC-01. Rebuild the exact report delta and account for all material findings independent of warning status. | Missing, extra or silently skipped report, or a material conclusion without a ledger row. | Five reports and 30 material findings; every eligible report is represented. | The runner computes the exact added path set. The structural review included the report with no warnings. | Entire earlier corpus remains outside this stratum. |
| IC-02. Verify exact evidence, evidence class, reproduction outcome, limit, falsifier and affected decision for every inventoried claim. | A claim lacks an inspectable source or numerical result, or the observed evidence class does not support the wording. | Recomputations agree with the scoped findings. The BAML dependency versions in the report differ from the recorded run versions. | The claim ledger records each review class, source, independent check, limits and affected study. The runner recomputes exact source and observation comparisons. | Keep actual missing inputs and full source/implementation proofs unresolved. |
| IC-03. Separate historical fixture identity, independent replay and normative authority. | Reporting a scoped arithmetic or finite output as general proof, treating a fresh replay as the old execution, or transferring authority from the wrong source. | Preserved four I/O primitive assumptions and 14 syscall assumptions, ordinary unchecked states, and untested production parser, reuse, authority and recovery boundaries. | The runner pins applicable accepted ADRs and compares the archived experiment identities at their original revisions. | Preserve any gates beyond the exercised fixtures. |

## Prior evidence and alternatives

Earlier [claim reconciliation](RT-00-LATEST-EXTERNAL-VERIFICATION.md) checked public verifier packages, a historical proof archive and independent submitted examples. The [evidence-label review](RT-00-QUALITY-LABELS-AND-WARNINGS-2026-12-18.md) checked warning disagreements. This study covers a distinct report delta. Screening only reports with structural warnings would skip [RT-11's native action observations](../../toolchain-and-collaboration/RT-11/RT-11-CONSUMED-CONTRACT-NATIVE-ACTION.md). The warning-first checker emits 33 warnings across the five original report blobs and zero for that report. Their nine material claims are still included. A structural comparison cannot decide whether a saved observation covers a required migration, authorization or durability criterion.

## Definitions and method

A material claim is an evidence statement whose falsity changes the interpretation or use of an experiment. The ledger uses one primary evidence class per material finding. An experiment is a claim about a bounded action with a recorded outcome. A conditional observation records an actual verifier or runtime state that still carries explicit assumptions. A model result follows from the fixture or candidate encoding under stated premises. A source or receipt observation claims only what the pinned source or artifact shows. The original toolchain executions, independent comparisons of saved evidence and live policy decisions are distinct.

```mermaid
flowchart LR
    D["Two exact Git publications"] --> S["Five added implementation reports"]
    S --> C["30 material claim records"]
    C --> P["Exact source and archived result identities"]
    P --> R["Independent recomputations and scope comparisons"]
    R --> A["Affected open criteria and accepted authority"]
```

The [claim ledger](RECENT-IMPLEMENTATION-CLAIM-CENSUS-01/claims.tsv) records one source location, primary evidence class, tested scope, independent check, falsifier and affected decision per finding. The [machine receipt](RECENT-IMPLEMENTATION-CLAIM-CENSUS-01/evidence.json) binds the ledger to exact Markdown lines, source and evidence blobs and independent results. The closed cohort contains 14 experiment findings, 12 source or receipt observations, two conditional observations and two model results.

## Findings and evidence classification

| Report and scope | Claims | Independent check and evidence boundary |
| --- | ---: | --- |
| [RT-33 mandatory independent I/O](../../formal-verification/RT-33/RT-33-VCG-MANDATORY-INDEPENDENT-IO.md) | 5 | Read the exact maintained selector AST and three workflow blobs. `check_libc_io` and `check_shared_errno` remain selected. Reconstruct four payloads and expected bytes at O0/O3 in each of two runs, checking 16 saved launches. The managed receipts preserve four primitive and 14 syscall assumptions. Their publication, reimport and build records share one fresh snapshot per run. This exercises one independent leaf of eight retained workload groups. |
| [RT-33 restricted discovery follow-up](../../formal-verification/RT-33/RT-33-VCG-INDEPENDENT-IO-DISCOVERY.md) | 5 | Recompute the same payload expectations against 48 saved launches across the three paired discovery runs. Both modes preserve the same partial verifier outcome, unchecked reimport and O3 text. O0 text differs between modes despite equal sizes and observed behavior. The committed execve projection records two rustc attempts and four launches per optimization per mode. The original raw trace was not rerun as part of this audit. |
| [RT-01 generated staged BAML client](../../language-design/RT-01/RT-01-BAML-STAGED-PARSER.md) | 5 | Independently parse all 68 original replies with duplicate-key rejection and compare the 52 resulting objects to the saved projections. All 12 duplicate controls select their first value in the generated projection and differ from their last-value control. The four fenced replies preserve the underlying value. Recount 12 strict and 20 generated-route acceptances. These are fixed public raw inputs and saved gate outcomes. |
| [RT-11 consumed contract and native action](../../toolchain-and-collaboration/RT-11/RT-11-CONSUMED-CONTRACT-NATIVE-ACTION.md) | 9 | Compare exact provided and required identities, call edges and verification states. Compare each seed's 12 raw timing/artifact samples with the stable source and execution projection. Recompute all six distinct edited object identities per seed and their two native-object and one metadata-member path occurrences. There is no saved skipped compiler action. |
| [RT-24 snapshot mapping recovery](../../toolchain-and-collaboration/RT-24/RT-24-SNAPSHOT-MAPPING-RECOVERY.md) | 6 | Check the archived input receipt and the 7 × 3 × 4 combination of histories, policies and interruption states. All 84 saved exits match their phase expectations. Each history/policy case recovers one exact commit across the four exits and records one separate-clone reconstruction, for 21 clones. Six negative controls and the divergent Git control preserve refusal. No full Toolchain recovery route was used. |

**BAML provenance discrepancy.** The pinned reproduction text states Pydantic 2.12.5 and Pydantic Core 2.41.5. The producer's installed-distribution metadata calls record Pydantic **2.13.4** and Core **2.46.4** in the exact published receipt. Both sources agree on BAML 0.226.3. The scope correction is to cite the receipt versions when reproducing that run. Whether the two older versions produce the same projection is unmeasured. The values, duplicate decisions and counts above remain independently reproduced from the stored raw bytes.

**Timing claim and units.** For RT-11 seed 37, the original fresh request median is 346,284,151 ns and the primed request median is 378,806,318 ns. The exact ranges are 307,858,186–369,918,926 ns and 355,023,294–388,324,211 ns, respectively, matching the original chart's rounding. Seed 91 has medians of 329,309,230 ns and 380,383,104 ns. Three matched requests per mode and seed at a build-request boundary cannot establish a reuse speedup. The raw data and chart-generation script belong to the original report. This claim census adds no fresh timing or chart.

## Limitations and falsification

No original compiler process, generated BAML client, hosted verifier CI run, syscall implementation, raw process trace or faulted Git process was re-executed here. The independently written checker recomputes from recorded inputs and raw projections and verifies source and authority identities. This can falsify digest, count, matching and interpretation claims. It cannot make the observation producer independent of its original toolchain or synthesize absent experimental evidence. The normal API refusal concerns a proposed argument and does not validate authenticated remote action admission. The Git receipt cannot infer power-loss behavior or interrupted production Toolchain recovery.

## Decision boundary and draft traceability

The ledger maps each entry to `baml-client-parsing`, `vcg-10-migration.c4/c5`, `compiler-invalidation.c2`, `build-action-authority.c2` or `snapshot-mapping-recovery.c2`. Accepted [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) retains migration and proof admission prerequisites. Accepted [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md) and [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md) do not ascribe action authority from equal machine code. Accepted [ADR-014](../../../draft/adr/014-git-semantic-merge.md) and [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) do not select a lineage recovery policy proved by these fixtures. Correct the pinned reproduction metadata in the live BAML report while retaining its historical inputs. Keep the corpus-wide [registry tests c3 and c4](../registry/stage-0.json) open beyond the five-report cohort.

## Reproduction and quality review

Use CPython 3.12.14 and Git 2.56.1. The [runner](RECENT-IMPLEMENTATION-CLAIM-CENSUS-01/check.py) reads exact Git objects and needs only the Python standard library. The new study receipt compares byte for byte with hash seeds 37 and 91.

```sh
study=research/research-management/RT-00/RECENT-IMPLEMENTATION-CLAIM-CENSUS-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" > /tmp/llmlang-implementation-claim-census.json
cmp "$study/evidence.json" /tmp/llmlang-implementation-claim-census.json
```

Q1 passes for exact traceability. Q2 passes for inspectable scope and replay. Q3 passes for classifying the reviewed bounded outcomes. Q4 passes for the parse, denial and historical identity controls. Q5 passes for retaining normative and open decision boundaries. A separate full reading of all 30 material groups was not performed. Diagram structure was verified against the runner and counts, without hosted rendering.
