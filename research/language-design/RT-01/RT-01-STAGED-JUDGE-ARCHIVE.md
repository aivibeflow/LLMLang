# RT-01 archived evaluator provenance across staged releases

[PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption) and the [A–F contract study](../../../agent-test-tasks/CONTRACT-STUDY.md) require independent evaluation of the first frozen implementation before feedback. In [T30](../../../agent-test-tasks/examples/T30-longitudinal-maintenance.md), five cumulative release packets share one task ID. The [existing trace reducer](../../../agent-test-tasks/TRACE.md#independent-contract-assessments) checks event consistency, group conditions and equality between the terminal and assessment pins. It leaves the authenticity of report contents and the completeness of the issued rule inventory to the reviewer. This replay exercises that reviewer-side boundary with independently fixed organizer inputs and invented results.

## Fixture and proposed archive check

The checker verifies the public T30 source, assignment renderer and [preflight receipt](RT-01-PUBLIC-ASSIGNMENT-PREFLIGHT.md) at one repository revision. It re-exports all five participant packets and compares their digests to the reviewed preflight. The five digests are distinct although every packet uses `T30`. The first and fifth packet are therefore useful controls for an unchanged task label with different cumulative requirements.

One invented arm-F run records a single final judge call. As specified in the trace protocol, the optional A–F summary covers the first snapshot and the cumulative outcome; its attached stage report preserves later release detail. The organizer separately issues the exact study, model/reasoning settings, oracle and packet schedule and records invented supervisor snapshots for the first and final artifacts within each of the five stages. The frozen first stage supplies the assessment's `first_sha256`. The fifth stage supplies the terminal candidate. The fixture's two synthetic rule IDs and one synthetic control ID illustrate completeness. They do not replace T30's real requirement inventory.

The prototype uses one declared canonical UTF-8 JSON encoding for its invented objects. It verifies the exact canonical report digest, complete issued start envelope, report scope and oracle, ordered release receipts, candidate and first/final archive objects, and equality between the report's judgments and the assessment. It also checks that the assessment's rule/control IDs equal the frozen inventory. The expected start and stage receipts come from a separate fixture boundary. A live organizer would have to issue and protect both inputs independently of the participant and evaluator report. A canonical digest establishes identity under that encoding. It contributes no independent judgment of the asserted results.

```mermaid
flowchart LR
    P["Re-export and pin all five T30 packets"] --> I["Independently issued trial scope"]
    S["Supervisor freezes first and final snapshots for each release"] --> A["Exact staged archive join"]
    I --> A
    R["Final judge report and projected assessment"] --> A
    R --> T["Existing trace accounting and pin-equality checks"]
    A --> E["Receipt coverage, scope and archived byte identity"]
    T --> E
```

The lower branch implements the existing reducer's structural responsibilities. The upper branch is an optional research check for the archived subjects and required IDs. A standalone reducer stays useful for sanitized traces whose exact report stays access-controlled.

## Observations and refusals

The valid synthetic trace passed both paths. All ten invented archive objects resolved to the five separately frozen stage receipts. With the same task and stage structure, eleven independently changed controls still pass the ordinary structural reducer when supplied individually, and the archive check refuses all eleven.

| Changed control | Research archive outcome |
| --- | --- |
| Changing reasoning settings in the event start | Different issued trial |
| Using the exact first public packet digest at stage five | Different frozen stage |
| Changing the oracle revision or the report's scope and computing the new report pin | Different report oracle or scope |
| Omitting the third stage receipt | Missing stage |
| Replacing the assessment's first snapshot with the valid first snapshot of stage five | Different first snapshot |
| Replacing the final candidate in the trace and assessment with the valid stage-four candidate | Different final snapshot |
| Removing one rule from both report and assessment | Incomplete issued inventory |
| Changing report bytes or candidate archive bytes with the corresponding recorded digest unchanged | Different report or candidate bytes |
| Changing a rule classification only in the projected assessment | Different assessed outcomes |

The last control would change the structural reducer's requirement alignment from 2/2 to 1/2 in this fixture, even with identical trace and report pins. Removing an entire rule would produce 1/1. This distinction explains why archived judgment matching and inventory coverage matter in addition to the pin join. These observations are expected from the documented interface boundary. The reducer is not designed to fetch archive payloads or establish reviewer authority.

This rehearsal does not execute the [T30 reference workload](RT-01-T30-LONGITUDINAL-MAINTENANCE.md), grade a live participant or validate when any real snapshot was taken. It checks a narrow proposed archive join, with no adoption of a storage schema or new acceptance gate. Production use would have to reconcile authenticated issuer roles, exact artifact bytes and encoding rules, completeness, access permissions, clocks and actual model/evaluator trials. The same issuer separation applies whenever an experimental change swaps model settings, prompt, Toolchain or evaluator, while the arm must still be defined in advance.

## Reproduce

Use CPython 3.12.14 and Git. The [runner](STAGED-JUDGE-ARCHIVE-01/check.py) verifies the source inputs at `7e5c75c5da8b8ff6d0019119804f5dc0eeec5f29`. The [receipt](STAGED-JUDGE-ARCHIVE-01/evidence.json) archives the invented source objects, report, trace, assessment, the unchanged structural projection and each refusal's mutant identity. Both hash seeds reproduce identical receipts. The existing contract-trace suite also passes all nine tests. The Mermaid source was reviewed against the checker. Hosted rendering was not exercised. All events and outcome labels are invented, with no measured timing or performance.

```sh
study=research/language-design/RT-01/STAGED-JUDGE-ARCHIVE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/archive-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/archive-$seed.json" || exit 1
done
```
