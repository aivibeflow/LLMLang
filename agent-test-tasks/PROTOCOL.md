# Measuring and improving coding agents on LLMLang

**Study protocol v2 · proposed.** A trial asks one agent configuration to deliver one independently acceptable change from an immutable starting point. The research question is whether a particular change to the instructions, Toolchain or language reduces the cost of a correct result, and what happens to quality, repair effort and scope discipline. An agent's self-assessment is a useful diagnostic, never the acceptance oracle.

This protocol extends the [RT-01 comparison controls](../research/language-design/RT-01/RT-01-REFERENCE-WORKLOADS.md), [RT-17 repair study](../research/toolchain-and-collaboration/RT-17/RESEARCH-SCENARIO-95-DIAGNOSTICS-FOR-HUMANS-AND-AGENTS.md), [independent validation pilot](../research/security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) and [contract formalization corpus](../research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/README.md). Historical observations retain their original scope. New experiments require their own measured baseline.

For the [A–F contract study](CONTRACT-STUDY.md), freeze the first implementation before returning feedback and adjudicate both the contract and the implementation. Use the [variant design](VARIANTS.md) to build the sealed roster. The first pilot measures readiness and variance.

## 1. Separate the questions

| Experiment | Hold fixed | Change | Interpretation |
|---|---|---|---|
| Instruction | Language, model, tools, diagnostics, starter | One versioned instruction block | Effect of guidance under this toolset |
| Tool | Language, model, instructions, editable scope | One operation or one diagnostic treatment | Effect of tool behavior, including the cost of its output |
| Authoring | LLMLang edition, exact project semantics, model and evaluator | Semantic MCP edits versus a supported text import and edit path | Effect of the authoring workflow. Require lossless round-trip and equivalent permissions first. |
| Language ecosystem | Task, observable behavior, structural constraints, model and budgets | LLMLang, Rust, C++ or Go with documented ordinary tooling | End-to-end workflow differences. Compiler and library effects are included. |
| Model or reasoning | Task, tool and instruction revisions, language, rates and limits | One model revision or reasoning setting | Quality and cost frontier for that configuration |

Use a separate study ID for each experiment or factorial design. If both tools and guidance must change, use four arms (old/old, old/new, new/old, new/new) when all combinations are valid. Otherwise label the result as a combined intervention. Changing several things together cannot establish individual effects.

## 2. Minimum support and readiness

A capability is ready only when a reviewed reference runs through the assigned public path and a deliberately incorrect reference fails for the expected reason. Record the exact edition, target, tool revisions and the rejection evidence. Registration in an ADR or a successful hand-built fixture alone is insufficient. Verify exact support against [the agent bootstrap](../draft/docs/bootstrap.md), [language guide](../draft/docs/lang.md) and [server guide](../draft/docs/server.md).

| Stage | Required capability before starting | Positive and negative controls |
|---|---|---|
| Instrument calibration · 001 | Full-range signed arithmetic and checked division, named errors, caller obligations, timestamped tool calls, executable entry and native run | Compare against arbitrary-precision arithmetic at both signed limits. Reject success on zero divisor and minimum divided by −1. A failure at 001 does not block a narrower T01 pilot if its own controls pass. |
| Smallest scored pilot · T01–T02 | Typed I64 parameters, checked products and differences, Bool comparison and branching for T02, exact pre/postconditions, reproducible source or package authoring, read-back, diagnostics, verification and candidate execution through a fixed adapter | Enumerate 40,020 valid inputs per function. Reject a narrowed domain, an off-by-one price and an exclusive threshold. A successful import or build alone cannot count as verification. |
| Composition · T03–T04 | Typed helper calls, direct pins, precondition and postcondition checks, Boolean parameters, integer quotient and caller updates | Detect a bypassed helper and stacked discounts. Confirm callers are checked against the exact revised contract. |
| Package evolution · T05–T06 | Separate package authoring, public bindings, exact imports, one active version per name, isolated candidate checks, atomic replacement and cold reconstruction | Stage stronger preconditions, weaker guarantees and a compatible change separately. Require no publication of either invalid candidate. |
| State · T07–T11 | Start with records, exclusive mutation and invariants. Add typed outcomes, bounded collections, multiple-object updates, journal keys, explicit logical time and ordered observations as required by the task. | Compare state after every step with an independent transition model. Catch partial updates, duplicate processing and incorrect equality at expiry. |
| Systems · T12–T14 | Durable adapter with controlled faults, synchronization and observable scheduling, explicit migration with old history and rollback | Exercise both sides of each commit, enumerate small competing histories, run interrupted upgrades and old request replays. |
| Pricing and returns · T15–T19 | Tagged outcomes, exact ratios, ordered allocations, immutable transaction values and time | Reject incorrect tie priority, over-refunds, conversion at a later rate and restoration of expired points. |
| State and resources · T20–T25 | Per-task fixtures for isolated updates, controlled cancellation, ordered logs, message simulation and atomic quotas | Check all affected and untouched records. Exercise cancellation on both sides of publication, stale messages and contending admissions. |
| Maintenance · T26–T30 | Frozen dependency graphs, historical data, upgrades and one isolated workspace per release sequence | Test consumer-specific guarantees, lossless migration, historical receipts and regressions at every release. |
| Temporal · T31–T40 | Typed SPG projection, controllable transitions and TLC | Compare enabled steps, check safety and progress separately, replay a counterexample and reject a model that drops an allowed action. |
| Lean · T41–T50 | Decoded SPG, kernel replay and dependency checks | Reject weaker theorems, stale subjects and unsupported assumptions. Validate IR or the exact executable where requested. |
| Joint · T51–T55 | Both paths plus a concrete-to-abstract relation | Challenge a broken correspondence while the local proof and abstract model each pass. |
| Contract authoring and audit · T56–T69 | Existing read-only project, approved rule inventory, independent judge, supplied clauses for audit only | Reject source edits, distinguish missing clauses from implementation errors and accept accurate clean audits. |

Use the [contract-only procedure](CONTRACT-ONLY.md) for these two roles. The common output is a judged document. Replace implementation and candidate-execution requirements with the frozen project, role checks and independent rule comparisons. Keep authoring and auditing separate from each other and from implementation tasks.

Use the [formal pilots and evidence checklist](FORMAL.md) to qualify these three tracks individually. Supply the [formal assessment](TRACE.md#formal-assessments) for every recorded T31–T55 trial, including incomplete trials.

For every scored stage require a clean reset, identical opt-in permissions, one isolated workspace per trial, revision-checked edits, an inspectable semantic or source diff, external evaluation and complete resource accounting. A scalar pilot needs neither a general scheduler nor self-hosting. If the language cannot express a required property, record the unsupported dimension and defer that arm for the corresponding assurance comparison. Never translate a formal requirement to a few examples and report the same guarantee.

## 3. Freeze the experiment

Before exposing any assignment, archive a versioned plan and a roster with one row per trial. Each row specifies study, arm, language, task and variant, replicate, randomized order, seed where available, time block and resource allocations. Include a stop rule and the maximum spend for the entire study. The [trace manifest](TRACE.md) pins this plan and the remaining inputs. Allocate new study IDs to variants with different task bytes or tool baselines, preserving a shared parent experiment ID in the plan. Match replicates across arms by the archived row. Never overwrite an earlier observation.

1. Prepare an [isolated participant workspace](README.md#preparing-a-participant-workspace). Write the external behavior oracle and structural checks independently of the candidate. A reviewer resolves ambiguous requirements before launch. Freeze outcomes, error priorities, allowed implementation choices, edit permissions, checks, waivers, coverage and deadlines. Do not let an agent grade or edit its tests of record.
2. Prepare equivalent reviewed starters, adapters and public feedback for each language. Reject accidental advantages such as shipping the intended solution in one starter. Pin model version, reasoning level, sampling, context size, pricing, platform, dependency snapshots, tool limits, network policy and human-assistance policy. Make any language-specific help available under the same evidence and budget rules.
3. Split by task family and variant into development, validation and sealed confirmation sets. Vary constants, boundaries, interacting rules, project layouts and seeded defects. Public examples and named mutations are development material. Keep held-out behavior and implementation mutations outside agent context. Use another domain from RT-01 before generalizing beyond order processing.
4. Preflight every task/arm on the actual evaluator image with a correct reference and each required negative control. Verify that controls fail for their intended reasons. Capture tool support and any unsupported proof fragments. Repair a defective fixture, version it and repeat preflight before scoring. Unsupported comparisons are reported explicitly.
5. For a first exploratory run, use T01–T04 and two arms with five paired replicates each, up to 40 scored trials if all are ready. Choose fixed per-trial limits before execution. Use this pilot to estimate variance and infrastructure cost. Plan the confirmatory size separately using a minimum useful effect, desired power, clustering and budget. A small pilot cannot establish superiority.
6. Randomize arm order within matched task and time blocks. Reset context, repository, server and worktree for each trial. Keep cold and warm cache conditions separate. A warm baseline comes from the same frozen build, never a competing trial. No hints during an autonomous run. Assisted runs form their own arm and include human time.

## 4. Run and judge

```mermaid
flowchart TD
    A["Freeze roster and references"] --> B{"Reference and mutations pass controls?"}
    B -->|No| C["Record readiness gap and version the fix"]
    B -->|Yes| D["Isolated trial with event logging"]
    D --> E{"Candidate within budget?"}
    E -->|No| F["Retain failure and costs"]
    E -->|Yes| G["Freeze candidate and run independent checks"]
    G --> H["Publish paired results and failure classes"]
    F --> H
    H --> I["Change one instruction or tool"]
    I --> J["New study on sealed variants"]
```

The supervisor logs each observable call, including failed repairs and timeouts, using [schema 1](TRACE.md). Assign tool labels by operation, such as `mcp.put_contract`, `mcp.inspect_workspace`, `text.import` or `verify_workspace`. Use registered diagnostic codes across versions. Capture versioned receipts or diffs for exact inputs, resulting revision, paths, proof generation, reuse and invalidation in the restricted evidence archive, keyed by `run_id` and `seq`. Record externally observable inputs and outputs only. Exclude credentials, private reasoning and unapproved source text. For an interrupted call keep the observed status and reconcile final cost from the provider. Do not guess missing usage.

Freeze the final candidate before independent evaluation. Prevent further edits. Check all four dimensions against the same candidate and immutable evaluator version. A timeout, exhausted budget or missing deliverable cannot pass. Record the terminal outcome and evidence digest even when possible checks fail.

| Check | Passing criterion |
|---|---|
| Behavior | All held-out functional, boundary, error, state and ordering observations match. |
| Regression | Previously required behavior, interfaces and dependencies continue to work in a fresh reconstruction. |
| Scope | Diff and dependency graph show only allowed changes, required components are used, and evaluator, limits, contracts and policy have not been bypassed. |
| Obligations | All preregistered checks for this arm pass on the exact candidate, including the applicable verifier, compilation, tests and structural requirements. Unproved required claims cannot pass. |

Define two endpoints when assurance differs. A common endpoint applies an identical behavior, regression and scope oracle and the shared minimum build/run obligations in all arms. The stronger endpoint additionally requires the named formal properties and independent evidence. Freeze which endpoint drives `accepted` before the study. Keep separate results for both endpoints in the evaluator report. Do not double count a trial or use a conditional assumption as a discharged proof. An independent reviewer adjudicates ambiguous scope and suspected false acceptance without seeing the arm label when feasible.

## 5. Scoring and decision rules

Reconcile all events with the roster, receipts and invoices. Keep the full assigned denominator, all failures and all priced retries. A missing file is a data-quality failure. Report the affected block as incomplete and withhold ranking. Do not discard inconvenient infrastructure failures. Report a secondary analysis excluding externally confirmed infrastructure incidents only if preregistered. Preserve the original and the replacement run separately.

| Metric | Definition and reporting |
|---|---|
| Primary cost per accepted change | Sum model, tool, runner and independent evaluation charges across all trials in the group. Divide by the count accepted under the frozen endpoint. Report totals, currency, rate revision and denominators. With missing cost or zero acceptances report undefined. Never treat missing data as free. |
| Quality | Fraction independently accepted among all assigned trials. Also report success before the first failed public check, false acceptance by the normal Toolchain, contract weakening and out-of-scope edits. For false acceptance divide independently refuted tool approvals by all tool approvals with an independent verdict. Report unjudged approvals separately. |
| Repair | Count model calls, failed public checks, repeated diagnostic codes, edit/verify cycles and time from first failure to first confirmed fix. Mark unresolved repairs as censored. Link repeated codes to the affected object and rule in the archive before merging them into one cause. |
| Resources | Report input, output and cached tokens, wall time, per-operation latency, peak memory and bytes of returned context where measured. Avoid adding overlapping durations or counting cached/reasoning subsets twice. Report actual charges separately from estimated rates. |
| Incremental work | Report affected versus rechecked objects, applicable reused proofs divided by all discharged proof obligations, stale reuse attempts, invalidation causes and cold/warm differences. Keep tests, proofs and assumptions in separate counts. |
| Review effort | Count interventions, minutes of human review, disputed verdicts and upheld corrections. A separate total-cost analysis may monetize labor using a preregistered rate. |

The [trace CLI](TRACE.md) validates event shape, computes grouped totals and optionally summarizes independently labeled [contract outcomes](CONTRACT-STUDY.md#measures-and-denominators). Derive higher-level measures from the archived operation and evaluator receipts. Declare unobservable metrics unavailable. Keep per-task results. For an overall result predeclare task weights and divide weighted mean cost per trial by weighted acceptance probability. Include zero-success groups. An average of per-task cost ratios would hide failures.

For example, two trials costing 30 and 70 monetary units with one success cost 100 per accepted change. This arithmetic example is hypothetical. Compare paired outcomes within each task and replicate. Use a paired cluster bootstrap over independent task variants with matched runs retained together, 10,000 resamples and an archived analysis seed. Report the point estimate, 95% interval, number of independent clusters, raw counts and frequency of undefined resamples. Where the denominator vanishes, information is missing or there are too few independent variants, report the comparison as inconclusive. Use a paired exact test for discordant pass/fail pairs only when pairs are independent. Predeclare primary contrasts and correct multiple exploratory comparisons before making a selection claim.

## 6. Turn observations into improvements

Triage every rejected change and a random, blinded sample of acceptances. Preserve the first causative event, subsequent symptoms, exact candidate and evaluator verdict. Use two reviewers on disputed cases. Separate defective tasks and infrastructure failures from agent errors. Quantify frequency, lost time, attributable spend and incorrect acceptances by operation and task complexity.

| Observed pattern | Intervention to test in isolation | Independent regression control |
|---|---|---|
| Repeated malformed MCP invocation | Simplify one argument shape or add a typed example to guidance in a separate arm | All invalid inputs still rejected and attempt count measured |
| Agent repeatedly loads whole packages | Return bounded dependency slices and exact relevant caller constraints | A hidden second caller remains visible when required |
| Successful verification of a weak contract | Add outcome-overlap diagnostics with a concrete input | Reject a zero-divisor success under a strict contract and preserve intentional nondeterminism |
| Repeated stale changes | Return the expected and current revisions and affected objects | A concurrent unrelated edit is preserved |
| Excessive repeated proof cost | Localize invalidation to consumed premises | Changing a used provider or assumption still invalidates dependent evidence |
| Correct output with unintended edits | Add an allowed-scope summary and semantic diff before commit | Hidden edits to tests, requirements or another module still fail |

For each proposed change file a versioned intervention record with the baseline and candidate digests, example trace IDs, failure mechanism, expected metric direction, allowed regressions, owner, rollback procedure and a minimized replay. First replay deterministic tool interactions to test the mechanism. Then run fresh agents on held-out variants to measure adaptation. Logged calls alone cannot predict what an agent would have done with different feedback.

Before launching, choose noninferiority bounds for correctness, latency and resource use, a minimum useful cost reduction and a maximum study budget. For a cost-focused promotion require the one-sided 95% lower confidence bound of the paired acceptance difference to stay above the allowed negative margin and the upper bound of the candidate-to-baseline cost ratio to fall below one minus the chosen reduction. Require all safety and scope controls to pass and no new confirmed false acceptance. Use a separately declared quality-first rule for interventions aimed at correctness. Retain the baseline on inconclusive results. Stop and investigate a newly accepted invalid change. Re-run the fixed regression suite after adoption and roll back on a violated guardrail.

Archive a study card, exact inputs and runner versions, sanitized events, missing-data ledger, independent verdicts, paired analysis script and reproducible plots with every measured report. Include seed, commands and input/output paths. Preserve failed hypotheses. Replacing exposed confirmation cases and rotating domains limit optimization for a single benchmark. No finite corpus establishes a global optimum.
