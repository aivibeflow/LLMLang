# RT-01 — Contract-only preflight and A–F accounting controls

PLAN §7.5 allows a deterministic harness rehearsal when live comparisons are unavailable. The [contract-only jobs](../../../agent-test-tasks/CONTRACT-ONLY.md) and [A–F comparisons](../../../agent-test-tasks/CONTRACT-STUDY.md) need independent observations for the isolation of task inputs, the correctness of submitted clauses and bodies, diagnostic attribution, and costs across failed or repaired attempts. This study exercises those paths using public fixtures. No participant answers or live model costs were collected.

```mermaid
flowchart LR
    R["Public contracts and exact frozen project"] --> W["Prepare role-specific workspace"]
    W --> F["Check received file set and input digests"]
    R --> J["Judge domain, admissible outcomes and body independently"]
    P["Public native T04 checks plus invented trial events"] --> T["Check trace and assessment pins"]
    J --> T
    T --> M["Report exact counts and preserve missing denominators"]
```

The prepare/check command tests durable workspace bytes and file layout. Runtime enforcement and validation of document contents need separate evaluators. The finite pricing judge evaluates both public policy and the frozen implementation. The A–F controls exercise the trace reducer under assigned inputs and simulated feedback, with evidence provenance distinguished from invented events.

## Contract-only workspace and pricing judge

The published assignment commands produce one brief and one project for each of T56–T69. Every pair receives its shared frozen project. Only audit briefs contain supplied clauses. All 14 synthetic submissions with the correct output shape pass the byte and file gate. All 126 invalid workspace controls are rejected. The nine controls per role are missing output, the other role's output, an extra file, changed brief, symbolic link, hard link, invalid UTF-8, blank text and an embedded NUL. A placeholder submission can pass this gate because it checks form. The separate frozen-project suite passes all seven public project checks.

On the frozen T56/T57 pricing project, the independent offer-table oracle and the supplied T57 cap and threshold formulation agree on all 80,002 direct helper inputs. The frozen implementation agrees with the policy for those inputs and for all 80,040 quote inputs. Four controls expose different adjudication mistakes.

| Control | Distinguishing result |
| --- | --- |
| Treat an equivalent cap and integer threshold expression as a behavioral defect | Full-domain agreement. An audit finding based on those expressions would be a false alarm. |
| Require the frozen body's tie choice from all conforming bodies | Twelve positive helper ties permit two labels. At gross 1,200 the frozen body selects Store, and Member is also valid. |
| Let a losing offer supply the label or restrict the helper to reachable quote products | The losing label is forbidden on 78,978 helper inputs. The reachability restriction removes 43,494 admitted helper inputs across both member values. |
| Use the public early-cap mutant | One direct helper input refutes it. At gross 2,999 for a member it returns 250 instead of 249. Every reachable quote still agrees. |

These observations distinguish contract equivalence, allowable implementation choices and body conformance. The document-specific quality result is limited to pricing. The other six projects have file-gate and public fixture evidence. Their full clause-level judgments and human or live model performance remain open.

## A–F accounting

The [native T04 qualification](RT-01-T04-NATIVE-QUALIFICATION.md) supplies actual reference, early-cap and rounded mutant dispositions. The [synthetic accounting runner](CONTRACT-STUDY-HARNESS-01/run.py) feeds those exact proof identities into eight example trace scenarios that exercise A through E and the two F maintenance feedback conditions. The traces contain invented calls, latency and prices. The [schema-1 reducer](../../../agent-test-tasks/TRACE.md) checks those traces and binds each independent assessment to the exact final candidate and report hashes.

| Accounting control | Expected reducer behavior |
| --- | --- |
| A blinded rejection | Detection counts. There is no repair denominator. |
| B clean first candidate | No initial defect is available for a detection rate. |
| C one diagnosed repair and one unknown, unpriced check | Detection is one of two. The known repair costs 300 synthetic microdollars. The group's cost per accepted change is undefined because another invocation has no price. |
| D weak frozen contract | The verifier's pass counts as an escape when an independent oracle confirms the defect. |
| E two authoring roles | Both roles and the judge count toward cost. |
| F repair with a new regression | The fix is counted, the regression remains visible and the final change is rejected. |
| Replace the independent report hash | The reducer refuses the detached assessment. |

Use the file gate before independent judging. Apply the rule oracle to the exact frozen first candidate. Keep natural errors, seeded probes, unknown checks and pricing gaps separate in a live evaluation. The harness exercises accounting and known controls. It provides no estimates of participant behavior, relative arm performance or the cost of a live trial. Sealed variants and calibrated workloads remain required.

## Reproduce

Use CPython 3.12.14 and the current public assignment and trace tools. The [workspace runner](CONTRACT-ONLY-PREFLIGHT-01/run.py) and [workspace ledger](CONTRACT-ONLY-PREFLIGHT-01/evidence.json) retain input fingerprints and exact dispositions. The [accounting ledger](CONTRACT-STUDY-HARNESS-01/evidence.json) includes complete synthetic traces, assessments and reducer summaries with a separate record of the pinned native T04 verdicts. Two hash seeds agree in both fixtures. No live timings were measured. The Mermaid flow was inspected against the tests. GitHub rendering remains unverified.

```sh
base=research/language-design/RT-01
PYTHONHASHSEED=37 python3 -B "$base/CONTRACT-ONLY-PREFLIGHT-01/run.py" > contract-preflight.json
cmp "$base/CONTRACT-ONLY-PREFLIGHT-01/evidence.json" contract-preflight.json
PYTHONHASHSEED=37 python3 -B "$base/CONTRACT-STUDY-HARNESS-01/run.py" > contract-accounting.json
cmp "$base/CONTRACT-STUDY-HARNESS-01/evidence.json" contract-accounting.json
```
