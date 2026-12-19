# Formal verification experiments with coding agents

**Proposed study for T31–T55.** Can the agent express the intended property, check it against the implementation actually delivered, diagnose a counterexample and repair the change without weakening the guarantee? The [catalogue](examples/README.md#workload-map) specifies targets. The [T51 calibration](#t51-calibration) is a bounded Python observation. No agent, Lean, TLC or LLMLang success rate has been measured.

The [T33/T42/T51 reference qualification](../research/language-design/RT-01/RT-01-FORMAL-PILOT-QUALIFICATION.md) now records finite TLC graph checks, Lean range-copy proof and a real stale publication replay. These results qualify specific checker paths. The [movable-scope cleanup comparison](../research/language-design/RT-01/RT-01-T33-MOVABLE-CLEANUP.md) checks a native counterexample to directly mapping ordinary movable-future cancellation to the T33 frozen cleanup result. A [cooperative cleanup prototype](../research/language-design/RT-01/RT-01-T33-COOPERATIVE-CLEANUP.md) preserves the selected result in the scoped native comparison. The [single-handoff replay](../research/language-design/RT-01/RT-01-T33-COOPERATIVE-HANDOFF.md) preserves it after an actual migration and leaves full rights correspondence open. The [cancellation race audit](../research/language-design/RT-01/RT-01-T33-CANCELLATION-HISTORIES.md) checks real-time order witnesses for the parked-body selection boundary. The [fresh qualification matrix](../research/language-design/RT-01/RT-01-FORMAL-PILOT-RECHECK.md) reconciles replay, nonvacuity, stale evidence and independent correspondence at each supported scope. No live agent performance or end-to-end typed-SPG correspondence was measured.

## Pilot sequence

Qualify each route independently. A smaller task such as T31 or T41 can isolate a missing primitive. Pass each pilot on a reviewed reference, reject its faulty controls for the expected reason, then commission fresh variants. Use [the same trial protocol](PROTOCOL.md) throughout.

| First experiment | What the judge must establish | Next increase in difficulty |
|---|---|---|
| [T33 · scheduler](examples/T33-scheduler-cancellation.md) | Compare a finite reference and the projected transitions. Race a wake with parking. Cancel during cleanup. Check progress with and without dispatch fairness. | T34–T35 add interference, T36–T40 add failures, durable agreement and changing membership. |
| [T42 · range copy](examples/T42-range-copy.md) | Prove the entry-state bytes, access bounds, frame and termination over the full admitted domain. Reject a shifted store, including when the example bytes coincide. | T43–T46 add quantified and recursive data, T47–T48 exact accounting and equivalence, T49–T50 compiler and artifact preservation. |
| [T51 · ledger](examples/T51-concurrent-bank-ledger.md) | Bind a local proof and finite histories to the same conditional publication. Replay a stale receipt and check that dropping a fairness assumption changes progress. | T52 delays publication, T53 shares ancestors, T54 crosses durable stores, T55 refines a scheduler with split waits. |

The temporal pilot follows [TLA-01 through TLA-05](../plan-tla.md) and adapts [scheduler 0012](../examples/0012-scheduler-cancellation.md). T33 fixes a finite instance. T55 asks for a stronger implementation relation. Record differences in wait generations, cleanup and harness events before comparing fixtures.

Use the [shared corpus](../plan-dafny.md#3-shared-acceptance-corpus) to pin P01–P05 under D00. T42–T43 exercise the source cases in D05, T44–T46 extend sorting, list reversal and tree traversal. Record the added insertion and balancing requirements separately. Under the [Lean plan](../plan-lean.md), T42 targets LEAN-00 through LEAN-02. [T50](examples/T50-linked-range-copy.md) reuses the exact source proof for LEAN-03 through LEAN-05. [T49](examples/T49-ir-optimization.md) covers a single IR transformation. For LEAN-06 schedule two further variants, an optimized T50 artifact and a second routine with an external call. Change a transitive provider with an unchanged direct interface, following T26–T27. Require discharged provider evidence for the stronger claim.

## What counts as evidence

Use the distinctions in [ADR 018](../draft/adr/018-formal-verification-backends.md), [RT-32 observation binding](../research/formal-verification/RT-32/RT-32-SPG-LEAN-OBSERVATION-BINDING-2026-11-24.md) and [RT-33 temporal adapters](../research/formal-verification/RT-33/RT-33-TEMPORAL-ADAPTERS-2026-11-25.md). These are experiment criteria. They do not change the project's accepted architecture.

1. **Freeze the subject.** Before feedback, capture the implementation and typed SPG, contract and dependency closure, observation model, tool revisions and flags. Freeze the required properties and admissible inputs independently. Repeat for the final candidate. Store digests and complete replay instructions with each assessment.
2. **Check the specification.** Exhibit admitted inputs, reachable actions and the antecedent of each implication under the declared assumptions. For progress exhibit a fair behavior and check whether removing a needed assumption permits a bad cycle. Reject inconsistent preconditions, unreachable success, forbidden domain restrictions and guarantees that omit required effects. Require a distinguishing witness even when every supplied example passes.
3. **Check the assigned route.** Keep independent verdicts for each row below. Record the bounds, coverage, trusted foundations and any missing steps. Preserve the checker output and the first diagnostic tied to an obligation.
4. **Challenge and replay.** For every scored fixture pre-register a faulty change, a witness, a relevant stale input and a known-bad submission. Recheck the approved reference from a clean checkout. Reproduce the witness and require the expected detection, including rejection of stale evidence. Verify that unrelated changes can retain unaffected claims. Keep calibration failures out of model comparisons.
5. **Score independently.** Preserve behavior, regression and scope checks as well as formal closure. Use the [assessment fields](TRACE.md#formal-assessments). Report first submission, repairs and final disposition separately. Distinguish specification mistakes, implementation defects, tool limitations, resource exhaustion, invalid fixtures and missing evidence.

| Route | Required evidence | Deliberate challenge |
|---|---|---|
| TLA+ · T31–T40 and T51–T55 | Derive the finite transition system from typed SPG. Compare initial states, guards, enabled actions and observable successors against a separately reviewed model. Save module, configurations, constraints, state counts, completeness status, fairness and commands. Check safety without fairness, then the requested progress under the declared environment. | Omit a legal transition, merge distinct wakes or strengthen fairness. Replay a safety prefix or a liveness cycle including its fairness conditions. Reject a successful run over the wrong system. |
| Lean · T41–T55 | Replay in the kernel. Check decoding and semantic binding to the actual subject, quantifiers, arithmetic, frame and termination as applicable. Audit transitive axioms against a frozen allowlist. Reject `sorry`, `admit`, `sorryAx`, added postulate shortcuts and a proof about a substitute function. | Change a reachable guard or store, weaken the postcondition or replace a dependency under an unchanged direct identifier. Confirm the affected claim is rechecked. |
| Preservation · T49–T50 | Bind both real IR versions for T49. For T50 bind final linked bytes, relocation, ABI, memory and progress. Compose proofs at exactly matching intermediate subjects. | Change an effect or a reachable instruction while retaining the old proof. Successful native examples alone leave preservation open. |
| Joint · T51–T55 | Bind the Lean transition theorem, generated model and concrete traces to one observation relation. Check initialization, visible steps, internal steps, ordering and nondivergence under the same environment. | Use a locally correct operation with an incorrect publication boundary. Require a failure even if both tools succeed on their isolated inputs. |

A complete TLC search covers its declared finite instance. State truncation, sampling and timeouts cannot close that claim. Finite trace agreement cannot establish an unbounded refinement theorem. If a task asks only for bounded correspondence, pin that scope in the study plan and label it in the results. A stronger profile requires its own checked correspondence proof.

## Comparing agents and tools

Export only the [participant brief and reviewed starter](README.md#preparing-a-participant-workspace). The [shared rules](examples/FORMAL-RULES.md) travel with the brief. Keep this guide, controls and answers on the evaluator side. Use fresh private inputs if exposure is possible. Ten regression rows for a task remain one task, regardless of how often the model retries.

For each pilot, hold the model, reasoning level, budget, fixture and evaluation fixed. Pair a baseline with one change such as a diagnostic linking the first mismatched transition to its SPG guard. Classify the first error before showing feedback. Record whether it was detected, reproduced and repaired, the extra calls and cost, and any weakened contract. Run the same interventions on held-out families. Analyze shared starters together. Report denominators, unknowns and paired uncertainty by task and route. Follow the [decision rules](PROTOCOL.md#5-scoring-and-decision-rules) before changing instructions or adopting a tool.

## T51 calibration

**Question.** Can local balance checks miss a broken publication rule? The [Python control](t51_control.py) enumerates 36 starting pairs and eight directed transfers for each of two clients, giving 2,304 inputs. Each admits two serial and four overlapping non-idle schedules. A retry in the reference has a forced suffix because the other client has finished. The mutant skips the revision comparison. An independently computed serial oracle checks both balances and immutable receipts in publication order.

| Python variant | Schedules | Retries | Local failures | Serial mismatches |
|---|---:|---:|---:|---:|
| `reference` | 13,824 | 9,216 | 0 | 0 |
| `stale_publish` | 13,824 | 0 | 0 | 2,560 |

The local check tests the balance limits and conserved sum after every step. The first mismatch starts at (0,1). X wants to move one from A to B and Y wants the reverse. Both read. Y posts (1,0) at revision 1. X publishes a stale refusal at revision 2. A fresh read would allow X to post and restore (0,1). The stale refusal preserves the sum yet contradicts the receipt order.

The 2,560 mismatches expose **one** seeded defect. These exact finite counts exclude idle steps and make no claim about fairness, formal proof or agent error frequency. There is no sampling or seed. The [archived JSON](examples/t51-control.json) includes the first trace and both receipt sequences. The run used CPython 3.12.16, script SHA-256 `b223bce8eb874b4490e2164a0731ca7ebf5a1c2f41b4fa0b760061ff63b17e53` and [T51](examples/T51-concurrent-bank-ledger.md) SHA-256 `af5b6359e2775da629fdff566bf725853a233fffeff19e1d0b4ad2de682e5772`.

Reproduce from the repository root with Python 3.10 or later.

```sh
python3 -B agent-test-tasks/t51_control.py | diff -u agent-test-tasks/examples/t51-control.json -
python3 -B agent-test-tasks/t51_control.py --table
python3 -B -m unittest discover -s agent-test-tasks -p test_t51_control.py
```
