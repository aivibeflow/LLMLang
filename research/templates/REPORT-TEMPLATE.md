# <Research item / question>

**Registry study ID:** `<stable-id>` from the [plan](../../PLAN.md)

**Research item:** RT-XX / Scenario N / PLAN §X.Y / local experiment ID
**Status:** Not started / In progress / Completed for current scope

**Outcome:** Supported within scope / Refuted within scope / Conditional / Inconclusive

**Decision status:** No decision requested / Decision pending / Existing ADR with scope and link

**Baseline:** `<exact source commit SHA and branch>`  
**Evidence type:** Prior art / Model / Executable / Formal proof / Mixed  
**Updated:** YYYY-MM-DD  
**Normative boundary:** Exploratory only; no `draft/` rule accepted

**Protocol and inputs** — Full published commit SHA, files and frozen
controls. Record the independent check of publication before observation.
Identify amendments, failed runs and which trials were repeated. Distinguish
unverifiable chronology from a verified prospective trial.

When changing a registry criterion to `met`, include the
[verdict block](../research-management/registry/README.md#closing-a-criterion)
for that criterion in a cited report. Preserve the original raw inputs and
observations. Name the separate check and its negative controls. Leave each
unconfirmed criterion open with the next discriminating test in the plan.

## Problem and hypotheses

State the answerable question and scope. H1/H2: falsifiable claims, not conclusions.

## Practical research admission and stopping rule

Before registration, name the [practical execution gate](../research-management/registry/PRACTICAL-EXECUTION.md), downstream consumer, real code/data or proof artifact, unresolved material question, expected reusable result and decision that changes on each outcome. State the maximum budget, missing prerequisites, exact integration point, novelty relative to prior reports and stop condition. If a model is needed, bind it to actual source semantics, a concrete regression or an independently checked abstraction and identify the next real acceptance gate. If no meaningful result can be produced, record the blocker and defer without measuring or changing criterion status.

## Completion criteria and evidence

Copy the study ID and the agreed criteria before running the experiment.
Keep each criterion separately assessable. Include a row for every pending
criterion. Explain which question each negative result resolves and what
remains open after a bounded check.

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence link and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| c1 · ... | ... | ... | ... | ... |

Recompute every summary from the archived data. Check values, units,
denominators, sign and range against the prose and chart. Record the exact
revision used for historical reproduction separately from the revisions
reviewed for current applicability.

For live comparisons record each matched task, model and tokenizer identity,
budget, reachable positive control and raw response, including failed or
excluded attempts. Separate development and held-out data. Link the frozen
selection and independently recompute its identity. Report uncertainty by
independent task, all retries and total costs in the observed units.
Keep unmeasured costs explicit. Distinguish automated review from documented
human observations.

Identify the independent evaluator and its shared dependencies. Link the
raw inputs and demonstrate detection of changed verdicts, omitted or
duplicated rows and incorrect subject bindings. Give the exact clean-checkout
reproduction command and next test for every unresolved criterion.

## Prior art and alternatives

Link primary sources with editions/versions and compared alternatives. Identify rejected or deliberately excluded options.

## Formal model and assumptions

State definitions, grammar, axioms, bounds, profiles, assumed premises; or explain why N/A.

## Experiments and method

Name exact source revision, input fixtures, provenance, tools, versions, configuration, seeds, limits, independent oracle, raw output paths. For source-only studies/proofs, explain the type-specific reproduction route.

**Fixture:** `<path and digest or inline inputs; required if Evidence type is Executable>`  
**Tool versions:** `<exact versions and platform; required if Executable>`  
**Expected output:** `<exit code and invariant/range; required if Executable>`

```sh
# Exact reproduction commands for executable evidence; remove with N/A explanation otherwise
python3 -B path/to/experiment.py
```

## Results and evidence classification

Classify each material claim: Observation / Assumption / Hypothesis / Prior-art claim / Model result / Experimental result / Proof / Accepted decision. For claims affecting `draft/`, link a stable [claim register](CLAIM-REGISTER-TEMPLATE.md). A recommendation is not a decision.

| Claim ID | Claim | Primary class | Scope/bounds | Evidence pointer | Confidence and reason | Falsifier/missing evidence |
| --- | --- | --- | --- | --- | --- | --- |
| C-01 | <one sentence> | <class> | <scope> | <permalink/output> | <reason> | <counterexample> |

### Negative results, rejected options and UNKNOWN

Record failures, timeouts/UNKNOWN, counterexamples, and rejected alternatives, or justified N/A.

## Limitations and threats to validity

State missing source-to-model/compiler correspondence, untested targets, sampling and unverified assumptions.

## Decision boundary and recommendation

State the strongest conclusion the evidence supports. For each architecture question, give the existing LL identifier, current ADR scope and alternatives. Link each option to its claim IDs, cost, risk and downstream effects. Recommend an option under stated conditions or explain why the evidence cannot distinguish them. Name an observation that would reverse the recommendation. Keep the project decision open.

For unavailable inputs, describe the attempt, substitute check, missing observation, impact on conclusions and the exact follow-up to run. Keep participant outcomes, agent results, model checks, target measurements and authorization distinct. See [PLAN §8.3](../../PLAN.md#external-evidence-and-approval-dependencies).

## Draft impact and traceability

Link the RT or scenario, PLAN section, [LL question](../../PLAN.md#open-design-questions) if applicable and any affected specification sections. Give the relevant evidence for each proposed change. Link approval records only for decisions that already exist.

## Reproduction and quality-gate review

State exact outputs, environment, and Q1–Q5: pass / fail / N/A with rationale / not reviewed. Describe the separate agent review or independent check, shared inputs, discrepancies, resolution and remaining uncertainty. Structural checks alone cannot establish claim validity.

Before marking the study [completed for current scope](../../PLAN.md#autonomous-research), link the findings from the direction index and research register. Update affected taxonomy and dependency entries. Keep untested claims and pending decisions explicit.

See [quality review protocol](../research-management/QUALITY-REVIEW-PROTOCOL.md).
