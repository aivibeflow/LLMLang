# RT-00 — Technical review of the eight-claim handoff

**Research item:** RT-00, [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules)

**Status:** Completed for the eight selected technical dispositions

**Outcome:** The pinned evidence supports the reported boundaries. The examinations distinguish a reported historical failure, a formal theorem, a later accepted ADR and a prospective reproduction baseline.

**Decision status:** No quality-policy or architecture adoption. The human handoff retains its recorded status.

**Baseline:** `ff1295c1769bfe8546c4b63590c9f607349215ee` (claim sources); `9176a0144c43833b77511af6c1c71bdcea6d6797` (registers and current authority)

**Evidence type:** Pinned source and proof-receipt review, archived fixture replays, 2026-12-18

## Question, oracle and scope

The [handoff](../../quality-audit/2026-11-23-independent-review-handoff.md) asks for a source-bound answer about the strongest evidence for each of eight claims. The proposition under test is that each statement, evidence class and boundary can be recovered and distinguished from broader readings at its source. A mismatched theorem, violated fixture invariant, missing adverse result, or different source-bound authority would refute the corresponding disposition.

```mermaid
flowchart LR
    H["Fixed claim ID from handoff"] --> B["Check original report and evidence blobs"]
    B --> S["Read evidence and scope"]
    B --> R["Replay finite fixtures or inspect archived kernel check"]
    S --> G["Record Q1–Q5 disposition"]
    R --> G
    A["Decision record at the relevant revision"] --> G
```

The [bindings ledger](HANDOFF-AUDIT-2026-12-18/bindings.json) records all eight report and source blob checks, exact excerpts and the Lean receipt pointer. The [replay](HANDOFF-AUDIT-2026-12-18/replay.json) preserves fresh outcomes and the original commands for six selected checks. The independent JSON and scheduler decision tables and Git CLI witness reuse pinned model inputs and have different implementations from the fixture decision procedures. The Lean source review uses the earlier exact kernel receipt and a direct reading of the induction and local fold lemmas. There was no fresh Lean invocation in this audit.

## Individual dispositions

Gate cells follow Q1 traceable, Q2 inspectable method, Q3 evidence-labelled, Q4 adverse coverage and Q5 decision-safe. **P** = pass for the audited claim boundary, **F** = unresolved gap against the gate. The archived human review remains `PENDING` with `0/8` completed records. These are eight separate technical dispositions.

| Claim | Class | Q1–Q5 | Evidence, limit and potential disagreement |
| --- | --- | --- | --- |
| Q285-C2-01-1 | Checked proof in pinned receipt | P / P / P / P / P | `rewrite_preserves` equates the entire `evaluate input` result before and after rewriting, for any mathematical Int input and any term of the typed inductive grammar. There is no fixed depth or finite integer domain. Literal folding and zero addition use purity and sequence identities. The induction preserves each constructor's observation, including ordered events followed by failure. The archived kernel receipt reports `propext`, `Classical.choice` and `Quot.sound`. Source parsing, SPG lowering, fixed-width overflow, effect state, and compiled execution need separate correspondence. |
| Q285-C2-02-1 | Candidate technical contract | P / P / P / P / P | The report defines repository semantic state as the unit of correctness. ADR-014 at the handoff baseline is proposed. The later accepted [ADR-014](../../../draft/adr/014-git-semantic-merge.md) makes the scoped representation and validation decision. It supplies neither a universal semantic merge theorem nor automatic acceptance of the archived report's remaining schema choices. |
| Q285-C2-03-2 | Historical experimental observation | F / F / P / P / P | The report says 122 selected tests passed. A different discovery command ran 370, with one skip and two unsuccessful tests: `NEEDS_REVIEW` versus `UNKNOWN`, and `PermissionError` for the unavailable solver command. The author reports reproducing both on the base. The fresh focused 19-test pass on the handoff pin exercises the implementation but cannot attest the exact original modified working tree, full command environment or 122-test workflow result. |
| Q285-C2-04-2 | Scoped microbenchmark | P / P / P / P / P | Fresh execution confirms identical route sets and two feasible paths at 8, 12, 16 and 18 variables. The code warms DPLL2 and takes three-run medians for a nested conjunction, with the complementary branch. Each run finds a witness per feasible route. The fresh host differs, and no timing distribution or general SAT performance conclusion follows. A disagreement in branch sets would refute the scoped comparison even if timings improved. |
| Q285-C2-05-2 | Finite JSON policy experiment | P / P / P / P / P | Six tests pass; the existing independent table confirms 3,456 policies/input combinations, 504 accepted and 2,952 rejected. Missing `enabled` and explicit null are different under strict null rejection; null-as-absent uses the chosen default. Explicit false stays false. The separate parser control shows Python's last-wins duplicate-member collapse. The model does not decide duplicate-key policy for LLMLang. |
| Q285-C2-06-1 | Finite periodic model | P / P / P / P / P | Five tests pass. The independent transition table checks 21,840 words, 138 legal cycles and 114 weak-only witnesses under the fixed enabledness assumptions. In the examples B can be starved while intermittently enabled under weak fairness. Strong fairness excludes that particular cycle. The two-task round-robin bound separately assumes both tasks keep returning and remain runnable. These checks say nothing about real wakeups or unbounded liveness. |
| Q285-C2-09-2 | Provenance observation | P / P / P / P / P | The archived report calls the newer SQLite 3.53.1 source ID a future reproduction baseline because the original source ID was absent. The audited runner compares both SQLite version and exact source ID for the durable probe. The preserved run receipt applies to its distinct run. Original-run identity remains unresolved. |
| Q285-C2-11-1 | Closed Git/semantic fixture experiment | P / P / P / P / P | Seven tests pass and the Git-only oracle independently sees a clean candidate omitting its declared callee. The warm-store control can still answer a lookup; a fresh import rejects the missing value. The repaired tree restores closure. A complete LLMLang source parser and source-inventory derivation remain separate conditions. |

The rechecks agree with the two finite model counts and the Git negative control in the earlier oracle receipt. RT-07's use of arbitrary finite terms in a small grammar matters because the theorem has no numerical depth bound. RT-24's archived and later authority records answer different date-scoped questions. The SQLite source ID and focused identity suite both demonstrate why a verifiable current or later result must keep its own evidence identity.

## Reproduction

The static audit uses Git 2.54.0 and CPython 3.9 or later. Replays used CPython 3.12.12, SymPy 1.14.0 and mpmath 1.3.0 on macOS 27.0.1 arm64. The earlier proof receipt used Lean 4.36.0 on Linux x86-64. The comparison is about semantic fixture outcomes and source boundaries. Benchmark timings remain raw process output and were incidental to this review.

```sh
study=research/research-management/RT-00/HANDOFF-AUDIT-2026-12-18
out=$(mktemp -d)
python3 -B "$study/check.py" > "$out/bindings.json"
cmp "$study/bindings.json" "$out/bindings.json"
python3 -B "$study/check.py" --replay > "$out/replay.json"
```

A narrower evidence class remains preferable whenever a report cannot recover its original experiment. Preserve adverse outcomes, model assumptions, and revision-specific decision authority beside the claim that uses them. This audit is separate from the [24-document review](RT-00-QUEUE-TECHNICAL-AUDIT-2026-12-18.md) and leaves the other 16 claims in the second cohort outside its scope. Human review and quality-policy approval still require their own records. Mermaid source was inspected as text.
