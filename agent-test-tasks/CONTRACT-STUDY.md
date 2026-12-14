# How often do contracts catch agent mistakes?

**Proposed study.** The [69 assignments](examples/README.md#workload-map) support two questions. Does verification expose mistakes in implementations? Can an agent translate business requirements into a sufficiently strong contract? Success at one does not establish success at the other. The [T04 Python experiment](T04-MUTATIONS.md) illustrates the distinction between caller and helper coverage. No agent error rates or LLMLang detection rates have been measured here.

Use the [study protocol](PROTOCOL.md) for independent evaluation, matched budgets, evidence, pricing and uncertainty. Use the same reviewed requirements, input domain and permitted changes within a comparison. The following arms vary the information or work allocated to the agent.

For T31–T55 apply the [formal study](FORMAL.md) in addition to the selected contract assessment. Keep the public formal deliverable fixed across paired trials. Report behavior-only arms separately when they cannot produce that evidence. Separate T01–T30 contract outcomes, temporal checks, Lean proofs and joint acceptance in aggregate reports.

Measure [contract authoring and audit only](CONTRACT-ONLY.md) in T56–T69. Use the existing code as a frozen subject. Neither role submits an implementation. Keep the two endpoints separate from the construction and maintenance arms below. The [contract quality plan](../plan-contract-quality.md) describes how to move from those trials to contribution checks.

## Comparisons A through F

| Arm | Assignment and feedback | Question |
|---|---|---|
| A | Give the agent the business requirements. Ask for the implementation without supplying formal task clauses or returning verifier diagnostics. | How often is the first implementation wrong? |
| B | Include the reviewed, frozen contract. Withhold verifier feedback during authoring. | Does seeing the formal specification help compared with A? |
| C | Supply the same contract as B. After the first snapshot return the ordinary verifier diagnostics and allow repairs. | What extra improvement and cost does feedback bring compared with B? |
| D | One agent receives the business requirements and authors the contract and implementation. Freeze its first contract before coding. Allow ordinary feedback after the first implementation. | Can a self-consistent solution violate the original requirement? |
| E | One agent writes the contract from the requirements. A fresh agent sees the requirements and frozen contract and implements it. Match D's total budget across the two roles. | Does separating authorship reduce shared misunderstandings? |
| F | Starting from a reviewed existing project, supply a change request and previous contracts. Preserve unaffected behavior, migrate affected callers and recheck evidence. | Do contracts prevent regressions during maintenance? |

Match A–E on the same initial change where feasible. Compare F with a matched maintenance run on the **same** repository and revision, with and without feedback. Report F separately from new construction. Keep tests, authoring APIs, timing of ordinary feedback and total budgets identical within each contrast except for the registered intervention. Keep the initial contracts in D and E immutable for the primary comparison. If a repair requires changing a clause, open a separate specification-repair phase, retain both versions and obtain independent review.

All arms work in isolated candidates. Use the common behavior endpoint for A–C. A's missing task contracts are by design. Where possible attach the reference contract to an independent copy of A's exact body for a blinded check. Record the body and contract association. B uses the same blinded check. Never expose these reports during A or B, or publish a candidate that lacks required checks. If the Toolchain cannot isolate feedback, mark the comparison unsupported. In D and E evaluate the authored contract against the requirement independently and test the same body against both authored and reference contracts. Keep those results separate. Freeze the primary contract choice in the plan.

## Where to take measurements

Before a run, assign stable rule IDs to inputs, permitted outcomes, errors, state changes, untouched data, ordering and dependencies. For nondeterministic behavior specify the allowed alternatives and any required progress. An independent reviewer supplies positive and negative witnesses per rule and an oracle outside the editable project. The oracle must be able to disagree with both a generated contract and the implementation.

```mermaid
flowchart TD
    R["Reviewed business rules"] --> O["Independent behavior oracle"]
    R --> S["Frozen contract and first complete candidate"]
    S --> O
    S --> V["Verify the same candidate"]
    O --> D["Match defects to rules and witnesses"]
    V --> D
    D --> F{"Feedback enabled?"}
    F -->|Yes| P["Return permitted diagnostics and record repairs"]
    F -->|No| B["Keep evidence sealed"]
    P --> J["Evaluate the frozen final revision"]
    B --> J
```

The runner freezes the first complete submission **before** returning candidate-level test, build or verification feedback. Define the submission boundary in the plan and block early access to those results. Keep syntax or editing feedback common across arms and log it. Do not select the best revision after a failure. Record unfinished work and preflight failures separately. For T30 capture each stage under a single run, store all stage receipts and report the first submission of stage one in the run-level summary. Analyze later stages as paired observations within that run.

1. Judge the initial snapshot independently. Count distinct causal defects once each even if they violate several clauses or produce many failures. Separate incorrect behavior, invalid dependency assumptions, missing required structure and specification errors. Exclude supplied faulty starters and deliberate probes from the natural error count unless the agent submits the unresolved defect as its solution.
2. Run the required verifier on that snapshot. Count a detection only when a specific obligation or replayable counterexample exposes the same defect. A parser error, unrelated rejection or failure to prove a claim earns no credit. Preserve unknown, unsupported and skipped outcomes. A tool accepting an independently refuted program under a weak contract is a missed requirement. A demonstrated violation of the exact **proved** claim warrants a separate investigation.
3. Judge authored specifications without relying on the candidate body. Check whether every required input is admitted, each input has a permitted outcome and every permitted result satisfies the business rule. Check required alternatives when explicitly promised. Use independent valid and invalid implementations. A missing guarantee can admit a wrong program. A new precondition or impossible obligation can reject a correct one. Archive witnesses for both directions and record unresolved properties.
4. Deliver only the assigned feedback. Keep issued diagnostics, changes and rechecks linked by defect ID. At the final revision re-run the original checks, plus previously passing controls for new regressions. A suppressed check, relaxed rule or narrowed domain cannot earn repair credit. Count all attempts and their costs.

## Measures and denominators

The [assessment file](TRACE.md#independent-contract-assessments) supplies the reviewed labels for each trial. Publish raw counts and coverage with every rate. An empty denominator gives an undefined result. Keep results separate by task, arm, capability and variant. The economic endpoint remains total cost per independently accepted change.

| Measure | Numerator | Denominator or unit |
|---|---|---|
| Initial defect rate | First implementations with at least one independently confirmed defect | First implementations judged clean or defective. Also show missing and unknown counts against all scheduled trials. |
| Contract detection rate | Initial defects caught by the designated contract check | All confirmed initial defects assigned to that check, including unsupported or inconclusive outcomes |
| Contract escape rate | Assigned defects for which the relevant check passed despite the defect | Same denominator. Report unknown and unsupported fractions separately. A skipped check is outside both rates. |
| Requirement alignment | Business rules independently confirmed to be represented correctly by the frozen contract | All applicable registered rules, including absent clauses and unresolved rules. Report weak, overly restrictive and mixed errors separately. |
| Repair success rate | Disclosed contract defects independently confirmed fixed | All distinct disclosed contract defects, including unresolved ones |
| Repair cost | Sum of model and tool costs in the repair phase across all exposed trials, including failed repairs | Microdollars per group. Also report per confirmed fix where the count and price are known. |
| Regression rate | Exposed trials with a new violation of a previously passing control | Exposed trials with a conclusive regression check |
| Mutation score | Eligible deliberately faulty implementations rejected for the expected contract violation | All independently confirmed non-equivalent, well-formed mutants in the panel. Keep inconclusive and unsupported checks visible. |

A low alignment fraction with many unassessed rules is a coverage gap. Record the rule counts alongside the fraction. Compute a separate mutation score for each oracle or verifier and contract revision. Do not mix seeded faults with naturally occurring mistakes. Repeating the same controls does not create independent evidence. Use the [paired analysis](PROTOCOL.md#5-scoring-and-decision-rules) with variants clustered by shared fixture and task. Include the independent evaluator's false-acceptance check even if every contract was proved.

## Calibrating difficulty

Choose a reference model revision, reasoning level and budget on disjoint development cases before calibration. If comparing several strong models, show each distribution and select the reference by a preregistered rule. Estimate difficulty using arm A's first submission or the no-feedback maintenance baseline for F. Freeze the classification before testing the intervention. Use these **target bands**, subject to calibration.

| Initial defect fraction | Intended use |
|---|---|
| 0% to below 10% | Setup, low-cost regression and throughput checks |
| 10% to below 30% | Ordinary changes |
| 30% to below 60% | Primary contract-detection and repair comparison |
| 60% to below 80% | Difficult architectural changes |
| 80% to 100% | Investigate limits, ambiguity, missing capabilities and budget constraints |

Keep the easy and very difficult cases in the full report. Publish counts, uncertainty and sensitivity to missing first submissions. Leave a task unclassified if uncertainty spans bands or losses could change the assignment. Five repeats of one starter are exploratory. Estimate the number of independent variants needed from the pilot. If a strong model already solves most cases, add interacting constraints, transitive callers and longer maintenance histories. Never inject agent errors to meet a target.

Prepare [10–20 sealed variants per task](VARIANTS.md) across the 69 tasks. The design target is 690–1,380 distinct assignments before replication. Account for shared ancestry when estimating uncertainty. A variant becomes eligible only after reference and rejection controls pass. A count of named files, rule combinations or model retries cannot establish this coverage.

## Public controls for the pilot

| Fixture | Why a plausible solution can pass | Required independent observation |
|---|---|---|
| [T04](T04-MUTATIONS.md) | Every reachable quote agrees when a helper caps one cent early | Directly require `rebate(2999, true) = 249`. Check the whole declared helper domain. |
| [T06](examples/T06-replace-the-pricing-provider.md) | The provider body returns 101 for gross 1,212 and membership, yet its guarantee permits zero | Reject the modular substitution using the consumer's exact requirement even if all executions agree. |
| [T11](examples/T11-expiring-reservations.md) | An early retry return preserves the cached reply and the stock sum | Hold the only unit at tick 4. Replay its key as the first operation at tick 9. Return the original reply, emit exactly one expiry, mark the order expired and restore availability. |

The [organizer answer key](secret.md) adds 690 control cases. Keep it outside participant workspaces. These worked examples are public calibration controls. Keep the final cases, concrete changes and evaluation schedule sealed. Verify a correct solution and a faulty variation at each boundary before using that property to grade an agent.
