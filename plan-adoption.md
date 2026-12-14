# Adoption and release plan

**Proposed rollout.** Evaluate LLMLang on changes made by agents, beginning with our own compiler and server. An invitation to a controlled trial makes no production promise. Broad distribution requires both self-hosted components, independent contract review and evidence from external projects. Every stage below remains open.

The [research plan](PLAN.md#75-developer-experience-and-adoption) defines the adoption questions. The [bootstrap plan](plan-bootstrap.md) defines compiler and server deliverables. Here B4a means the native compiler rebuild in §4, B4b means its release checks and B5 means the LLMLang server in §5. The [contract quality plan](plan-contract-quality.md) defines CQ checks and the [trusted toolchain plan](plan-trusted-toolchain.md) defines TT checks. These labels keep product decisions separate from technical acceptance. Passing a register row never publishes an artifact.

## A01. Establish the experiment

Assign a study owner and an independent evaluator. Freeze the [trial protocol](agent-test-tasks/PROTOCOL.md), comparison arms, task variants, model, tools, time and spend limits, accounting for failures and rules for missing measurements. Preflight correct and faulty references on the assigned path. Start with T01–T04 if supported. In parallel use [T56–T69](agent-test-tasks/CONTRACT-ONLY.md) to calibrate contract authoring and audit on existing code. Keep author and auditor sessions isolated. Record unsupported capabilities. A test of the runner cannot qualify a language feature.

## A02. Demonstrate defect detection and specification quality

For T04 reproduce the [helper defect](agent-test-tasks/T04-MUTATIONS.md) through the actual verifier. For T06 reject a replacement whose public guarantee is too weak even when the current body returns the right example value. Compare a frozen reviewed contract, a contract written by the implementer and one by a separate agent under [arms A–E](agent-test-tasks/CONTRACT-STUDY.md#comparisons-a-through-f). Independently grade first contracts and implementations. Include a faithful contract on an incorrect body and a valid alternative implementation. Report the first failing requirement, escaped defects and repair cost.

## A03. Measure maintenance on existing systems

Compare matched maintenance trials with and without verifier feedback under arm F. Use T26 to find distant callers. In T27 migrate twelve current consumers, preserve twelve historical consumers through a second operation of the same provider revision and leave twelve independent consumers untouched. Inspect resolved paths as well as output. Verify the same candidate at commit and replay after a cold restart. Reject stale evidence and leave the prior graph intact on failure. Record affected and rechecked objects, accepted changes, review minutes and total cost including unsuccessful attempts.

## A04. Invite a controlled alpha

Publish a reproducible technical demonstration and an explicit list of supported features, assumptions and exclusions. Invite a small cohort to disposable workspaces. Supply installation and rollback instructions, an example change, a failing change and a reporting path. Apply TT03 to contributions that can affect the checker. A reviewer outside the PR must reproduce the example and the refusal from a clean checkout. Hold expansion if the only passing environment belongs to the author.

## A05. Deliver a developer preview

Package a pinned toolchain for one named host. Provide a one-command setup, an MCP configuration for a supported agent client, a first verified change, a failed edit with diagnostics and an uninstall procedure. Have an independent user follow only the published instructions. Verify that a stale workspace cannot overwrite another client's accepted change. Report setup failures, time to first success and required interventions. Invite additional users only for the tested workflows.

## A06. Integrate with an existing application

Publish a small versioned library and use it from an independently built client. Check the [C boundary](plan-libc.md), contract assumptions, failure handling and the supported target. Exercise an incompatible change and a staged rollback. Run T30 as a single five-release maintenance trial with cumulative checks, then repeat the key workflow in another domain. Only released versions qualify for package migration. For development revisions regenerate current inputs, update pins and recheck consumers. Keep the trial's application history distinct from toolchain format migration.

## A07. Qualify a limited beta

Require TT05 for the released self-hosted compiler and CQ04 results for both agent roles. Exercise the compiler on contributor changes with frozen contracts, approved contract changes and unauthorized weakening. Make a missing mandatory check block acceptance. If the server still uses the seed implementation, label that fact explicitly and keep access limited to the agreed cohort. B5 and TT06 remain mandatory for broad distribution.

## A08. Confirm value independently

Have an external team reproduce the trial on representative held-out projects. Compare matched behavior and scope with Rust, Go or C++ using ordinary tooling. Keep language, MCP, instruction and model effects separate. Include prices, failed repairs, reviewer time and all raw denominators. Publish a sanitized reproducibility packet, uncertainty intervals, exclusions and independent verdicts.

Before seeing results choose a quality-first or cost-first decision and record its minimum effect, tolerances, power and stop rules. For a cost claim follow the [paired decision rule](agent-test-tasks/PROTOCOL.md#6-turn-observations-into-improvements). For a quality claim require a predeclared reduction in independently confirmed escapes with bounded cost and acceptance regressions. Use fresh variants and cluster by shared project. Missing evidence, an inconclusive primary comparison or any new confirmed false acceptance keeps the claim open. Never pool Python calibration, formal evidence and live usage.

## A09. Authorize broad distribution and production support

Require TT07 on the exact shipping compiler and native server, CQ07 monitoring for the qualified workflows and A08 independent results. Before release the owner records the following decisions for each advertised target and profile.

- Confirm both components are implemented in LLMLang. Replay B4a, B4b and B5, including the absence of the legacy server at runtime. Reject a substituted binary or a proof for a different subject.
- Review both CQ06 coverage reports, trusted dependencies, residual limitations and contribution policy. An unsupported mandatory guarantee or missing approval blocks release. Include any separate evidence required for advertised Lean, TLA+, concurrency or interoperability capabilities.
- Close applicable [Stage 7](PLAN.md#75-developer-experience-and-adoption) criteria for scale, collaboration, recovery, reproducibility, trust and real-user workflows. Name maintainers, supported releases and a route for reporting defects.
- Rehearse staged deployment, withdrawal, restore and evidence invalidation. Begin with consenting users. Expand only after the agreed observation window passes. Suspend on a false acceptance, a broken recovery path or a breached operational limit. Restore the last approved build with its matching data and requalify before resuming.

Publish a decision record with evidence digests, approved scope, exclusions, owner and review date. Keep the previous supported profile when a new one fails. A scheduled date or a green self-build alone cannot close this decision.

## Task register

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A01 | planned | CQ01 | 018, 031 | Trial setup | Repeat an independent preflight | Exclude leaking fixtures | - | Pin runner and budgets |
| A02 | planned | A01, CQ03 | 029, 037, 039 | Contract trials | Distinguish specification and body failures | Reject a weak replacement | - | Run paired construction trials |
| A03 | planned | A02 | 015, 061, 069 | Maintenance | Replay selective updates | Catch a missed caller | - | Measure T26 and T27 |
| A04 | planned | A03, TT03 | 015, 031 | Alpha | Reproduce an external demonstration | Reject unchecked checker edits | - | Prepare controlled cohort |
| A05 | planned | A04 | 015, 031 | Developer preview | Install and verify independently | Reject stale edits | - | Exercise clean setup |
| A06 | planned | A05 | 019, 061 | Library consumer | Upgrade and recover a client | Reject incompatible call | - | Replay across releases and domains |
| A07 | planned | A06, CQ04, TT05 | 016, 039 | Limited beta | Check contributions with the released compiler | Reject unauthorized weakening | - | Verify cohort scope and compiler |
| A08 | planned | A07 | 018, 031 | Independent adoption | Reproduce a preregistered benefit | Withhold inconclusive claims | - | Collect external results |
| A09 | planned | A08, CQ07, TT07 | 015, 016, 039, 069 | Public release | Release approved compiler and native server together | Block missing server verification | - | Rehearse withdrawal and record approval |
