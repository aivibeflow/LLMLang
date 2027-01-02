# RT-00 — Receipt-level verification across seven continuation studies

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) requires substantive evidence review alongside structural checks. This review selects seven high-impact reports supporting the current compatibility assessment. It audits exact source inputs and computes key results independently from the published machine receipts. The cohort includes successful experiments, intentionally failing controls and two research mechanisms that do not run a live language model. The source was pinned at `2cbf37d6c45490dec0537d5b76289c5399f8c0df`. Selection is purposeful and provides no estimate of corpus-wide quality.

```mermaid
flowchart LR
    S["Pinned report and machine receipt"] --> I["Check report, data and named input blobs"]
    S --> O["Independently recompute claim-specific quantities"]
    I --> C["Read claim with its admission and authority boundary"]
    O --> C
    C --> D["List a falsifier and affected decision for each claim"]
```

| Claim and evidence class | Independent receipt check | Limit, falsifier and connected decision |
| --- | --- | --- |
| T33 native finite correspondence and two faults | Sum all statuses, derive 24,836 applied transitions per optimization, check 3,086,208 native requests and mutation disagreements. Toolchain reports `NO_OBLIGATIONS`. | A matching request with a changed queue, right, status or generation would refute the finite result. Full production scheduling, concurrency and fairness correspondence remain separate. [T33](../../language-design/RT-01/RT-01-T33-NATIVE-TRANSITIONS.md) · [LL-018](../../../PLAN.md#ll-018--specify-posix-concurrency-and-environment-dependent-semantics) |
| T51 finite native, TLC and transaction check | Independently recompute all 288 packed decision rows, count 32,256 replayed transitions from status counts and compare stale-refusal and reader history. | A history advanced by a stale read or a modeled transition with a different ordered receipt would disprove the finite composition. General source-to-proof and distributed fairness remain outside. [T51](../../language-design/RT-01/RT-01-T51-JOINT-LEDGER.md) · [LL-023](../../../PLAN.md#ll-023--define-complete-llm-patch-planning-and-validation-gated-commit) |
| Native and emulated capability issuer schedules | Recount use after successful revocation from event sequences, with four for possession, two for check-then-use, none for serialized use on each target. | A serialized trace with an admitted effect after relevant revocation would refute the finite correction. The measured schedules and issuer premises define applicability. [Issuer replay](../../language-design/RT-04/RT-04-PLATFORM-ISSUER-REPLAY.md) · [DEP-030](../RESEARCH-DEPENDENCY-MAP.md#3-directed-dependency-register) |
| Actual shipped length migration and authored equivalents | Normalize the two permitted call changes and compare the remaining function fields. Verify both exact historical IDs changed at the correct layer and all eight successful process routes agree. | An additional changed body clause, behavior divergence in either sink, or acceptance of the retired operation on the pinned later tool would refute the corresponding claim. Other writes and targets are unmeasured. [Migration](../../language-design/RT-01/RT-01-SHIPPED-LENGTH-MIGRATION.md) · [LL-022](../../../PLAN.md#ll-022--define-the-package-content-index-and-dynamic-provider-model) |
| DSPy held-out scoring with real verification and scripted responses | Judge first-pass 4/8 versus 6/8 and repaired 7/8 on both arms from row outcomes. The exact regressed case falls out of the independently computed final success set. | Development and held-out overlap or an unreported regressed case would refute the harness claim. Scripted outputs provide no live improvement or cost estimate. [DSPy](../../language-design/RT-01/RT-01-DSPY-INSTRUCTION-REPLAY.md) · [PLAN §7.9](../../../PLAN.md#79-ai-oriented-syntax-experimentation-and-mcp-session-observability-rt-31) |
| Native exact cache timing and work | Evaluate all seven full/incremental pairs of each case. Only exact unedited snapshots avoid all three compiler events. Compare each pair's process outcomes. | A changed case with a hit or a hit with incorrect bytes or observable would falsify the applicable policy result. Native fine-grained edit reuse is outside this observed data. [Exact cache](../../toolchain-and-collaboration/RT-11/RT-11-NATIVE-PACKAGE-REUSE.md) · [LL-021](../../../PLAN.md#ll-021--define-semantic-action-caching-and-incremental-compilation) |
| LLVM shared AOT/ORC behavior and negative controls | Recount the 12 combinations with 30 samples each and 3,553,920 checked calls. Verify all four mode/optimization fault returns. | A single mismatch at an admitted exact input disproves bounded behavior agreement. A common generated IR or oracle mistake could pass comparison. General memory and translation obligations stay open. [LLVM modes](../../compiler-and-translation/RT-13/RT-13-SHARED-LLVM-MODES.md) · [LL-020](../../../PLAN.md#ll-020--define-llvm-backend-role-and-semantic-boundary) |

Use the [machine-readable receipt](CONTINUATION-CLAIMS-01/evidence.json) for exact input and report blobs and the [validator](CONTINUATION-CLAIMS-01/check.py) for the calculations. This is a separate verification route for arithmetic, counts and provenance, performed in the same research session. It does not re-execute the original native and proof experiments or count as independent human review. Cohort limits and refutability satisfy the reporting part of Q3–Q4 within this scope. The adopted baseline and open LL questions carry the authority distinction for Q5.

```sh
fixture=research/research-management/RT-00/CONTINUATION-CLAIMS-01
PYTHONHASHSEED=37 python3 -B "$fixture/check.py" > continuation-claims.json
cmp "$fixture/evidence.json" continuation-claims.json
```

Replays at Python hash seeds 37 and 91 agree with Git 2.56.1 and CPython 3.12.14. The categorical outputs are reproduced without running original timing or simulation commands again. Mermaid source was inspected against the review route. Hosted rendering remains unverified.
