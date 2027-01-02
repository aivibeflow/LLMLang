# Coding agent experiments

We want to learn which changes to LLMLang, its authoring tools and its instructions help agents deliver correct software at lower cost. The unit of work is one independently evaluated change to a fixed starting project. This directory contains proposed experiments, a trace checker, synthetic examples and bounded Python controls. There are no live-agent results here.

## Where to start

| Document | What to use it for |
|---|---|
| [001 · Safe average and checked division](001-safe-average.md) | Calibrate setup, timing, verification, native build and execution. Keep this unbounded exploratory exercise separate from scored runs. |
| [T01–T69 · Individual assignments](examples/README.md#workload-map) | Assign progressively harder tasks, from a line total to distributed reservations, 36 package consumers and five successive releases. |
| [Formal study T31–T55](FORMAL.md) | Pilot the scheduler in TLA+, range copy in Lean and an optimistic ledger with both. Replay the [T51 control](FORMAL.md#t51-calibration). |
| [Contract-only study T56–T69](CONTRACT-ONLY.md) | Assign an existing project. Collect one contract or one audit, with no implementation changes. |
| [Contract study A–F](CONTRACT-STUDY.md) | Compare implementations and contract quality, freeze first attempts and measure detection, escape and repair. |
| [Variant design](VARIANTS.md) | Plan private cases and separate exploratory work from confirmation. |
| [T04 bounded experiment](T04-MUTATIONS.md) | Reproduce an error that escapes all 80,040 public-function inputs. |
| [Study protocol](PROTOCOL.md) | Select the comparison, check prerequisites, freeze trials, score results and evaluate a tool or instruction change. |
| [Trial events and cost accounting](TRACE.md) | Record observable activity, validate one JSONL per trial and summarize comparable runs. |
| [Architecture review](../review/2026-12-14-architecture.md) | See why interface updates, weak contracts and stale evidence are useful stress cases. |

Run these checks at the repository root with Python 3.10 or later.

```sh
python3 -B -m unittest discover -s agent-test-tasks -p 'test_*.py'
python3 agent-test-tasks/trace.py --assessments agent-test-tasks/examples/synthetic-assessments.json agent-test-tasks/examples/synthetic.jsonl
python3 -B agent-test-tasks/trace.py --formal agent-test-tasks/examples/synthetic-formal.json agent-test-tasks/examples/synthetic-joint.jsonl
```

The second command checks the log format, cost arithmetic and contract metrics on invented labels. The third checks the separate evidence requirements on a synthetic T51 rejection. Neither invokes an agent. The trace emitter, language-specific starter packages, held-out tests and independent evaluator must be provisioned by the experiment runner before a scored study. Keep hidden inputs outside the editable checkout.

## Preparing a participant workspace

For T56–T69 use the [two-file project procedure](CONTRACT-ONLY.md) instead of assembling an implementation task. For example, `python3 -B agent-test-tasks/assignment.py T64 --prepare trial` creates a fresh directory with the instructions and a frozen workspace service. After submission, run `python3 -B agent-test-tasks/assignment.py T64 --check trial` from the independent organizer checkout. This checks scope only.

The [organizer key](secret.md) holds ten private checks per assignment plus separate calibration probes. The filename marks its audience. Repository readers can see every answer. Use the organizer checkout only to prepare the trial and evaluate its output.

```sh
python3 -B agent-test-tasks/assignment.py T11
python3 -B agent-test-tasks/assignment.py T30 --release 1
python3 -B agent-test-tasks/assignment.py T51
```

1. On the organizer side, capture the selected command's standard output. Review this draft against all applicable inherited rules. Add the reviewed starter, public interfaces, required business rules, allowed scope, budget and only the material assigned to the [study arm](CONTRACT-STUDY.md#comparisons-a-through-f). For T30 export the next cumulative release only after the previous release passes.
2. Build an isolated workspace from an explicit list of approved participant files. Supply the reviewed brief and starter alone. If Git is needed, initialize a separate history from those files. Exclude the organizer checkout, remote access to it, answer key, judge code, test data, earlier transcripts, caches containing answers and reports. The exporter only selects text. The runner is responsible for this separation.
3. Before launch, check the exact files and resources visible to the participant. Save their manifest with the trial. Run the independent judge in a separate environment against a frozen candidate. Return only feedback allowed for the arm. Record any exposure, invalidate the affected blind comparison and replace its cases. Use fresh private cases for conclusions about unfamiliar tasks.

## First study

1. Calibrate with 001. Establish measured readiness independently for each task. Start with T01 and T02 once the public and hidden controls pass. Add T03 and T04 for calls and interacting rules.
2. Hold the model, reasoning level and resources fixed. Compare two instruction revisions on the same LLMLang tools. Then compare a single tool improvement with instructions held fixed. Use fresh sessions and held-out task variants.
3. For a cross-language comparison, run matched behavior checks on LLMLang, Rust, C++ and Go where the prerequisite matrix permits. State the assurance each arm actually delivered. Keep the end-to-end comparison distinct from the effect of a specific tool.
4. Escalate to packages and state only when the corresponding references and rejection controls pass. Report readiness failures. Do not assign agent failures to missing language support.

See [PLAN §7.5](../PLAN.md#75-developer-experience-and-adoption) for the adoption study and [RT-01](../research/language-design/RT-01/RT-01-REFERENCE-WORKLOADS.md) for cross-domain reference workloads.
