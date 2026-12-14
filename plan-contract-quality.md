# Contract correctness, completeness and review

**Proposed implementation plan.** Start during bootstrap. Qualify how agents translate requirements and review contracts before using their work to protect the compiler and server. A proof that a body meets its contract can coexist with a missing business rule.

Completeness here is relative to an independently reviewed requirement inventory, observation model and supported profile. A reviewer can still miss a requirement. Keep that risk visible when reporting coverage. These steps extend the [review and verification gates](PLAN.md#review-and-verification-gates). No agent, checker or target is qualified by this document.

```mermaid
flowchart TD
    R["Approved requirements"] --> I["Independent rule inventory"]
    R --> C["Candidate contract"]
    I --> Q["Check meaning and coverage"]
    C --> Q
    C --> P["Check body and bindings"]
    B["Exact implementation"] --> P
    Q --> G["Admission decision"]
    P --> G
    M["Independent fault controls"] --> G
```

All three inputs to admission must agree. For example, a server might return the required rejection for a stale commit and still overwrite the published snapshot. Only an independent requirement about preserved state reveals the missing clause.

## CQ01. Freeze the reviewed rule inventory

Assign a reviewer independent of the change author. Start from approved requests, clarifications, applicable ADRs, public interfaces and caller requirements. Give each rule a stable ID and revision. Record its authority, scope, criticality, admitted inputs and states, required and forbidden observations, allowed alternatives, affected operations and assumptions. Include an ordinary example, a boundary case and a distinguishing failure where applicable. Review the inventory for missing rules against the source material before scoring.

Track each rule through contract clauses, generated obligations, checks and evidence for the pinned revision. Review the reverse mapping for invented constraints. Use [ADR-078](draft/adr/078-function-descriptions-and-caller-derivations.md) for supported descriptions and caller derivations. Keep the study ledger external where fields are unavailable. Resolve conflicting requirements with their owner. Keep disputed rules visible and block the affected claim until clarified.

## CQ02. Compare meaning independently of the body

Use the [formalization corpus](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/README.md) to calibrate the judge. Freeze the first contract before feedback. Have the judge reconstruct its meaning without consulting the candidate implementation.

1. Check parsing, typing, widths and units. Exhibit reachable pre-states and triggers. Check that the contract admits every required input and defines at least one legal behavior for each. Check invalid inputs against the specified failure policy.
2. Check that every permitted behavior satisfies the approved rule. Include errors, state before and after the operation, unchanged data, ordered effects, cleanup, termination and progress where required. Preserve every explicitly promised choice. Flag arbitrary restrictions on algorithm, representation or execution order.
3. Return a witness for each omitted, weak, excessive or contradictory clause. Keep unresolved requirements separate from unsupported features, timeouts and disproved claims. Compare an independent plain-language reading with the approved intent. A successful rendering round trip checks fidelity to the contract only.
4. Separately check body conformance, provider refinement and caller obligations under [ADR-039](draft/adr/039-unified-compilation-and-contract-verification.md). Report a faithful contract on a faulty body as two distinct verdicts.

## CQ03. Challenge the contract and the verifier

Build separate panels on isolated copies. Keep the frozen project, approved rules and judge unchanged. Pre-register expected outcomes and the rule each fault distinguishes. Use the [proof obligation benchmark](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/README.md) to test whether required checks survive generation and translation.

| Change under test | Expected result |
|---|---|
| Omit rollback, change an inclusive bound or apply an effect twice | The frozen contract rejects the faulty implementation for the intended rule. |
| Remove a guarantee, reverse a quantifier, change the observed state or promote a guarantee to an assumption | The independent checker identifies the lost rule even if the body still passes. |
| Exclude a required boundary input or make a precondition contradictory | A valid witness fails admission and the reviewer flags the overrestriction. |
| Substitute a valid implementation or logically equivalent contract | The result remains acceptable. Recompute affected evidence. |
| Suppress a generated obligation or substitute an obsolete receipt | The independent inventory comparison rejects the incomplete verification report. |

Count a fault once. A parser error, an unrelated failure or lack of proof earns no detection credit. Require an independent justification to exclude an invalid or equivalent mutant. Retain the exclusion list, surviving witnesses and unknown results.

## CQ04. Qualify authoring and audit independently

Run the [contract-only tasks](agent-test-tasks/CONTRACT-ONLY.md) on frozen existing projects. Even IDs T56–T68 allow contract authoring only. Odd IDs T57–T69 allow an audit report only. Keep the implementation and evaluation inputs immutable in both roles. Reject scope violations. Supply fresh, independent sessions and reviewed audit candidates, including correct contracts. Hide evaluator answers, paired submissions and other agents' findings. If the body disagrees with the rule, preserve the rule and report the discrepancy.

Before testing, freeze the model, reasoning level, instructions, tool revisions, budgets, sample size, approved thresholds and disjoint project families. Pin a hidden confirmation set. Pair alternatives on the same fixtures, cluster variants sharing a project and report uncertainty under the [study protocol](agent-test-tasks/PROTOCOL.md#5-scoring-and-decision-rules). Compare with [arms D, E and F](agent-test-tasks/CONTRACT-STUDY.md#comparisons-a-through-f) separately to measure the effect of implementation access and maintenance. Keep first submissions and final revisions distinct.

For authors, report first-pass acceptance over all assigned trials, rule alignment, excessive restrictions and accidental acceptance of defects. For auditors, report confirmed findings over all findings, known defects correctly located over all known defects and false alarms on clean contracts. Include omissions, unsupported judgments, costs of failed attempts and repair rounds. Qualify each role only for the measured configuration and scope. No model result exempts a contribution from review.

## CQ05. Enforce the approved change boundary

Compute the semantic difference from the accepted revision. Inspect the affected callers, bindings, proofs and transitive dependencies. Keep the approved baseline and the evaluator outside contributor control.

- For a body-only change, retain the approved contract and prove the candidate against it. For a new operation, require CQ01–CQ03 before admission.
- For changed clauses, check the old admitted domain and required results against the new contract. Recheck satisfiability, implementation conformance and consumers even for a stronger guarantee.
- Require explicit, independently approved requirement changes for any reduced guarantee, strengthened precondition, removed obligation or additional assumption. Preserve the previous rule, rationale, approval and affected callers. Never count weakening a rule as repairing a failed implementation.
- Evaluate the exact staged candidate through verification and commit. Reject stale evidence after a relevant edit. Preserve the previously published state on failure. A PR that changes its own checker must also pass the [trusted toolchain checks](plan-trusted-toolchain.md).

## CQ06. Define the compiler and server coverage report

Build a repeatable report for each declared profile before applying it to self-hosted artifacts. Enumerate the reachable graph from actual entry points, including helpers, generated code, callbacks, cleanup and native providers. Reconcile this with the critical-function list and explain every exclusion. Record external trust assumptions with owner, scope and justification. Rebuild the inventory after changes to discovery, bindings or target. Challenge the collector with a deliberately missing dependency.

Start with compiler lowering, obligation generation and translation correspondence, then server verification, invalidation, commit, isolation and recovery. Replay a changed overflow behavior and a rejected commit that modifies state. Require the report to identify the failing rule, subject and evidence in each case.

**Proposed acceptance targets for each critical scope** apply separately to the compiler and server. Keep raw counts alongside rates. An empty denominator is undefined and cannot establish coverage. Review inapplicability independently. Unknown, unsupported, missing and conditional evidence cannot close mandatory obligations.

| Measure | Target and denominator |
|---|---|
| Rule alignment | 100% of all mandatory registered rules independently confirmed correct and covered |
| Function coverage | 100% of inventoried critical functions have reviewed contracts covering their required observations |
| Proof coverage | 100% of independently expected mandatory obligations discharged with applicable evidence |
| Mandatory controls | 100% of required faults and unauthorized weakenings detected for the intended reason and every required valid alternative accepted |
| Independent mutation score | At least 95% of eligible non-equivalent faults rejected for the expected reason, reported separately for body and contract mutations. Unknowns stay in the denominator. |
| Blocking findings | Zero confirmed false acceptances, unjustified trust assumptions or unresolved mandatory checks |

The broader mutation panel probes individual checks. The final admission process must reject every confirmed invalid critical submission even if a particular check missed it. Preserve the exact subject, oracle, assumption set and replay receipts under [ADR-069](draft/adr/069-package-verification-run-history.md) where applicable. Hand the method and its tested controls to the [trusted toolchain plan](plan-trusted-toolchain.md) for application to real builds.

## CQ07. Monitor drift and withdraw unsupported claims

After qualification, sample accepted changes for blinded review and triage every rejected critical change. Re-run affected controls on each change and repeat blind qualification after a material change to the model, instructions, supported semantics or judge. Preserve paired before-and-after reports, versioned counterexamples and intervention costs. Promote discovered defects to regression cases and replace exposed holdouts.

On a confirmed false acceptance, suspend the affected qualification, invalidate dependent evidence, assess impacted releases and restore the last independently approved workflow. Require corrected regressions and fresh independent replay before resuming. Publish the residual limits and decision with the [adoption plan](plan-adoption.md).

## Task register

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CQ01 | planned | - | 029, 078 | Reviewed requirements | Trace each rule to authority and observations | Detect an omitted failure rule | - | Review and pin the inventory |
| CQ02 | planned | CQ01 | 026, 037, 039 | Typed contract | Check both directions of semantic alignment | Reject a vacuous domain | - | Implement independent comparisons |
| CQ03 | planned | CQ02 | 018, 039 | Fault panels | Distinguish invalid and equivalent changes | Detect omitted obligations | - | Qualify both mutation panels |
| CQ04 | planned | CQ03 | 018, 078 | Frozen projects | Report author and auditor results separately | Reject edits to the implementation | - | Run blinded T56–T69 trials |
| CQ05 | planned | CQ03 | 015, 029, 039, 069 | Staged contribution | Enforce exact approved rule changes | Reject simultaneous body error and weakening | - | Integrate semantic review with commit |
| CQ06 | planned | CQ05 | 015, 016, 039, 069 | Compiler and server | Replay the coverage method per profile | Detect a missing reachable dependency | - | Build reports and control fixtures |
| CQ07 | planned | CQ04, CQ06 | 018, 069 | Qualified workflow | Reproduce withdrawal and reinstatement | Prevent reuse of withdrawn approval | - | Establish recurring sampling and response |
