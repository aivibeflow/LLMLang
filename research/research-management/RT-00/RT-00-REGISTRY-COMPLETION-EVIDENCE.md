# RT-00 independent review of recent registry completion evidence

- **Registry study ID:** evidence-label-review.
- **Local experiment ID:** rt-00-registry-completion-evidence.
- **Status:** Completed for six recent completion transitions and their six newly met criteria.
- **Decision status:** No decision requested.
- **Baseline:** 6855a0a2b6f65a743541d377dd8e5e19d8ca4232.
- **Delta base:** 24ba4ca6322aafd5c279ce49121eb0be12edcd33.
- **Evidence type:** Mixed. Exact registry changes, source review, independent fixture checks and retained bounded execution evidence.

## Problem and hypotheses

Can a recent completed research registry label be traced to evidence that supports the exact criterion at its stated scope? Include all studies present at both pins under research/research-management/registry, excluding the archived MVP file, whose status changes to completed in the delta. For each selected study include every criterion that changes from non-met to met, or is newly recorded as met, and identify its exact supporting report paths. Record differences between criterion completeness, structural validation, archived independent verification, native behavior, and accepted project decisions. Exclude newly proposed studies without an earlier registry record, statuses unchanged between the pins, and earlier closed cohorts. Retain all base and final report IDs without carrying authority across scopes.

## Completion criteria and evidence

| Criterion and test | Falsifier | Observed result | Exact evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| RC-01. Recover every newly completed study and criterion from exact registry bytes. | Missing or extra study, criterion, evidence link, or an unexplained historical criterion rewrite. | Six studies go from partial to completed, each with one newly met criterion. All six criterion texts are unchanged. | The runner resolves exact report and checked PLAN links from the two registry snapshots. | Later completions require a separate review. |
| RC-02. Independently check the material evidence for every selected met label. | The linked report leaves its newly marked criterion unresolved, or evidence cannot establish its stated result. | The six bounded labels match their stated evidence. Two fresh replays also reproduce archived bytes. | The receipt independently recomputes or compares the relevant saved case results and source scopes. The report distinguishes paths freshly executed from retained native results. | Clearly separate any unexecuted artifact and native replay obligation. |
| RC-03. Detect whether structural validation or research completion transfers beyond evidence scope. | An evidence class, retained native result or accepted decision is overreported, or broader guarantees are treated as met without specific evidence. | A zero-warning report and five reports with warnings coexist with supported bounded registry findings. These tests grant no language or deployment decision. | The separate structural receipt preserves 45 warnings, and the exact review maps applicable ADRs independently. | Preserve the later or broader checks outside the completed scope. |

## Prior evidence and alternatives

The [evidence-label study](RT-00-QUALITY-LABELS-AND-WARNINGS-2026-12-18.md) demonstrated five false warnings and one warning-free report with a differing replay environment. The [recent implementation census](RT-00-RECENT-IMPLEMENTATION-CLAIM-CENSUS.md) checked 30 findings across a preceding publication delta and found stale reproduction metadata. This pass selects from actual registry completion changes. Reviewing all documents added during the period would answer a different question, because some are support studies whose registry item remains partial.

## Definitions and method

A **completed criterion** is a bounded research question with the explicitly recorded observable result, including negative outcomes when those answer the question. A **structural warning** is the output of the Markdown checker at this study's pin. It neither tests evidence nor confers review approval. An **independent check** here derives an expectation from separately stated facts or reproduces existing exact artifacts. A **native observation** is a result of the pinned original compiler/runtime or local Git execution, with the provenance boundaries given in its report. An **accepted decision** is an existing accepted ADR at the exact source pin.

```mermaid
flowchart LR
    A["Two exact registry versions"] --> B["Six transitions to completed"]
    B --> C["Six newly met criteria and linked reports"]
    C --> D["Independent case and identity checks"]
    C --> E["Structural warning check"]
    D --> F["Bounded criterion support"]
    G["Accepted ADRs"] --> H["Separate authority check"]
    F --> I["Review outcome"]
    E --> I
    H --> I
```

The [machine receipt](REGISTRY-COMPLETION-EVIDENCE-01/evidence.json) records exact source and report blobs, checked PLAN anchor lines, criterion strings and independent observations. The diagram keeps evidence of a result separate from signals about how the report describes it.

## Results and evidence classification

| Study and criterion | Independent check on the bounded result | Evidence deliberately outside the label |
| --- | --- | --- |
| [LLVM workload coverage c3](../../compiler-and-translation/RT-13/RT-13-REPOSITORY-LLVM-WORKLOADS.md) | Derive calculator and hello expectations for all 17 named input cases. All 102 saved ordinary process observations agree. Recompute 118,464 generated AOT comparisons from the raw trial denominators, three repeated builds per workload/optimization cell and timer summaries and ELF/debug byte sizes. Four direct/JIT selector requests record `InvalidArguments`. | The original generated outputs were aggregated by the producer, so the cumulative count is reconstructed without rerunning its LLVM driver. Ordinary Rust-based builds and generated AOT cases are different workload lanes. No same-program direct LLVM, JIT, optimizer theorem or production backend selection follows. |
| [Runtime migration cleanup c2](../../language-design/RT-04/RT-04-RUNTIME-MIGRATION-CLEANUP.md) | Re-derive the two ordered branch traces, debited balance `(8, 3)`, no-cancel credit to `(8, 5)`, and one release with no outstanding lease. Both saved processes agree. Check exact source, fresh publication/reimport/build identities, assumed primitives and refusal of direct C import. | The native task handoff and cancellation are observed. The lease and the injected failure are in-process provider fixtures and establish no real descriptor failure or cancellation during worker transfer. |
| [Public provider binding c3](../../semantic-representation/RT-05/RT-05-PUBLIC-PROVIDER-LIFETIMES.md) | Derive value, ordered completion markers and release of both original descriptors independently from all 40 saved observations. Value-only acceptance misses 24 defects. EOF alone misses eight retained readers. Progress alone misses 16 retained-descriptor failures. | These are actual POSIX observations at a synchronous provider return under the pinned empty foreign behavior contract. They establish no scheduler liveness, arbitrary resource lifetime, proof of the provider, or automatic acceptance rule. |
| [Operation implementation identity c3](../../semantic-representation/RT-05/RT-05-RECURSIVE-OPERATION-ENVELOPE.md) | Recompute all 1,920 output/trace pairs from parity and arithmetic without importing the candidate encoder in the checker. Independently compare 64 single-axis identity projections and eight retained refusals. A fresh ordinary Python candidate replay matches the archived receipt byte for byte. | The two encodings are bounded prototype candidates and preserve the accepted exact binding boundary. No production recursive admission, unrestricted canonicalization proof or native correspondence is claimed. |
| [Upstream migration c2](../../toolchain-and-collaboration/RT-24/RT-24-LOCAL-UPSTREAM-PIN-MIGRATION.md) | Fresh native Git replay reproduces the complete saved history. The checker independently compares exact declared tree bytes and direct parent links. It derives one conflict per case, lost intents 0/1/0 and recovery counts 4/4/2 for resolution, wrong resolution and abort. | Python exercise uses local physical Git history. Submission, semantic admission, real worktree synchronization, concurrent authors and interruption recovery remain distinct. |
| [Repository index round trip c3](../../toolchain-and-collaboration/RT-27/RT-27-REPOSITORY-RANGE-LINEAGE.md) | Sum 6/7/7 genuine frame observations and the seven-frame alternative. Reimport preserves all three snapshot IDs. Versions 2 and 3 share an implementation with distinct binding IDs. Compare the original recorded Git identities and its separate same-tree wrong-parent refusal. | The fresh review does not rerun the original native range binaries. Stored body equality and acceptance by both readers do not establish exact predecessor ancestry, generated behavior or sidecar adoption. |

All six newly met criterion texts were retained from the base. The selected reports provide observations answering their bounded questions. No independent mismatch requires reopening a label in this cohort.

### Structural warnings and falsifiers

The [structural results](REGISTRY-COMPLETION-EVIDENCE-01/structural-warnings.json) report 45 warnings across six exact source blobs. LLVM workload coverage is the zero-warning case. The checker says it could not locate negative or rejected cases in the public provider and recursive envelope reports, yet the respective saved observer fields record eight missing-commit, eight retained-reader and eight retained-writer failures, and each recursive encoding records four distinct binding refusals. Those two warning strings overstate what a structural test can determine. Layout and metadata warnings may still justify editorial review. This check does not adjudicate all 45 warning strings, and the flags alone would neither invalidate the bounded completions nor certify the warning-free study.

## Limitations and remaining work

This pass freshly executes the small local upstream Git experiment and the Python recursive candidate experiment. It uses original archived native evidence for the other four studies. It compares source and exact per-case receipts where available. It does not produce new Toolchain, compiler, runtime or range binaries, or independently repeat the conditions of shared-host wall-time measurements. The data contain exact bounded counts rather than population estimates. A future discrepancy in expected result, exact pin, adopted criterion wording or accepted authority could reopen the affected label.

## Decision boundary and draft traceability

[ADR-014](../../../draft/adr/014-git-semantic-merge.md), [ADR-016](../../../draft/adr/016-compiler-bootstrap.md), [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md), [ADR-024](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/024-package-directory-and-protobuf-dumps.md), [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md), [ADR-063](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md) and [ADR-070](../../../draft/adr/070-scheduling-effect-contracts.md) retain their accepted scopes. The registry completion observations add no new decision and do not promote an experimental candidate. They add independent support to the existing evidence-label study while leaving later registry transitions outside the evaluated delta.

## Reproduction and quality review

Use Git 2.56.1 and CPython 3.12.14. The [independent checker](REGISTRY-COMPLETION-EVIDENCE-01/check.py) streams pinned Git objects and compares structural source and raw observations with independently derived expectations. Both seeds produce byte-identical copies of this study's receipt.

```sh
study=research/research-management/RT-00/REGISTRY-COMPLETION-EVIDENCE-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" > /tmp/llmlang-registry-completion-evidence.json
cmp "$study/evidence.json" /tmp/llmlang-registry-completion-evidence.json
```

For the two fresh producer replays, materialize only the published runner and fixture for each named experiment, and the recursive encoder's three imported files at its pinned input revision. Run their existing report commands. The migration runner creates and removes disposable local Git repositories. The structural receipt uses the exact Markdown checker implementation at the review pin and the six report paths returned by this study.

Q1 passes for traceable exact sources and pins. Q2 passes for the inspectable selection and replay methods. Q3 passes for the recorded separation of native observations, archived checks and bounded candidate results. Q4 passes for the matched negative controls and independent falsifiers. Q5 passes for keeping research completion separate from project decisions. A second independent review of this review was not collected. The diagram was checked as source and was not rendered in the hosted interface.
