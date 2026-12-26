# RT-01 CONTRACT-ROLE-ISOLATED-04

Prospective protocol for [contract-author-and-auditor-trials/c2](../../../research-management/registry/stage-7.json)
under [PLAN §7.5](../../../../PLAN.md#75-developer-experience-and-adoption).
Base aa6074dbf2ea2333acca53531f2267a66abe8d3c. No trial results.
The [previous run](../CONTRACT-ROLE-ASTRA-03/REPORT.md) could not verify role
isolation on a shared filesystem. The [earlier qualification stop](../CONTRACT-ROLE-NATURAL-QWEN-02/REPORT.md)
motivates retaining the semantic gate even with a different transport.
Can isolated first answers fully specify each public project and diagnose
its body, and can independent auditors also assess the supplied clauses?
Any scorable error falsifies universal first-answer success. This matters
because fitting a contract to faulty code can conceal a defect.

Keep all seven unchanged [assignment pairs](../../../../agent-test-tasks/CONTRACT-ONLY.md).
Use the [trial rules](../../../../agent-test-tasks/PROTOCOL.md) within this
one-response design. These are public development assignments, exposed
in earlier work. No held-out, natural handoff, human, implementation,
backend performance or architecture claim. No change to ADRs. No private
variant access. A future sealed study needs separate custody, preregistration,
disjoint variants, starter checks and a published development selection.
This study cannot close sealed-assignment-calibration.

## Before any participant

Publish the exact protocol commit on the shared branch and independently
confirm reachability. Use that immutable checkout throughout. Preserve
the full SHA, tool versions, command logs, output digests and failures.
First reproduce the following development checks in order with CPython
3.12.16 and Git 2.56.1 from root, with shell pipefail enabled.

~~~bash
set -euo pipefail
d=research/language-design/RT-01
s=$d/CONTRACT-ROLE-ISOLATED-04
q=$d/CONTRACT-ROLE-NATURAL-QWEN-02
f=$d/CONTRACT-ONLY-PUBLIC-ORACLES-01
w=$(mktemp -d)
python3 -B agent-test-tasks/test_frozen_projects.py
python3 -B "$q/qualification-oracle.py" | cmp - "$q/qualification-oracle-observations.json"
python3 -B "$f/check.py" > "$w/replay.json"
python3 -B - "$w/replay.json" "$f/evidence.json" <<'PYTHON'
import json, sys
from pathlib import Path
live, archived = [json.loads(Path(p).read_bytes()) for p in sys.argv[1:]]
if live.pop("python") != "3.12.16" or archived.pop("python") != "3.12.14" or live != archived:
    raise SystemExit("oracle mismatch")
PYTHON
python3 -B "$s/test_dev.py"
python3 -B "$s/packets.py" "$w/messages"
python3 -B "$s/controls.py" | cmp - "$s/fit.jsonl"
~~~

The public oracle archive records Python 3.12.14. Check both runtime
versions explicitly and compare all remaining fields including source hashes.

[Packets](packets.py) replay the prior official preparation including
assignment.py --prepare, matching both source digests and baseline receipts.
The [roster](roster.json) pins each message, all rule IDs and the order.
After glass, sort T56 through T69 by SHA-256 of ASCII RT01-04/ followed
by the task ID. This fixed pseudorandom permutation disperses roles without
conditioning on outcomes. Dispatch in order, up to two concurrent calls.

[Organizer controls](controls.py) instantiate the precise public relations,
body arguments and audit witnesses. The [development fit fixture](fit.jsonl)
contains task, prompt SHA-256, reference SHA-256, reference bytes and
assignment.py --check receipt (null on glass). It tests document transport
and byte limits only. Before exposure have a separate reviewer reconstruct
the [rule interpretation](../CONTRACT-ROLE-ASTRA-03/PROTOCOL.md) and
[oracle](../RT-01-CONTRACT-ONLY-PUBLIC-ORACLES.md) from public sources,
check each reference and reject its negative counterpart (invert its body
judgment with unchanged evidence). Require detection of every listed
counterexample, including separate revision and snapshot mismatches,
both posting frames, prefix order, both certification routes and propagated
errors. Reject a false alarm on equivalent pricing. Freeze this review.
On ambiguity or failed control stop and revise prospectively.

## Transport gate and budgets

Use separate fresh visible chats, requested gpt-6.3-astra, medium reasoning,
one literal message file per chat, one final plain UTF-8 Markdown response.
Disable tools, retrieval, memory, attachments, project context and prior
messages. No additional examples, feedback, repairs, retries or API calls.
Keep service sampling and hidden limits at the same provider defaults.
Do not claim an attested backend build. Per slot at most 16000 request
and 12000 response bytes. No imposed token or time cap. Record elapsed
milliseconds including failed attempts. Provider timeout counts as failure.
Before launch verify transport accepts each actual request and reference
size without truncation by non-generative round trip on the chosen client.
If token limits apply, obtain exact tokenizer receipts for every pair and
verify fit before launch. Stop if unavailable. Maximum 16 participant
calls and 32 separate review documents. Stop on Work/Codex remaining
below 50 percent, unavailable isolation evidence or service change.
Preserve incomplete slots and stop reason. Never replace a participant.

~~~mermaid
flowchart LR
    P[Published protocol] --> F[Controls and context export check]
    F --> G[Two isolated glass roles]
    G --> D{Both independently accepted?}
    D -->|No| S[Stop and retain failures]
    D -->|Yes| L[Publish gate and roster]
    L --> T[14 new isolated chats]
    T --> C[Custodian freezes first bytes]
    C --> A[Reviewer A]
    C --> B[Reviewer B]
    A --> R[Locked replay]
    B --> R
~~~

Only the assigned message goes to each participant. A separate custodian
must be able to inspect an authoritative per-chat export of visible context,
settings, tool availability and events, completion state and original answer.
Check the absence of extra messages, enabled tools, inherited state and
cross-chat access. Preserve private exports and first bytes independently
of organizer and reviewers before any judgments. An instruction promising
no tool use, pasted answer, or single operator assertion cannot pass.
If the platform cannot supply this evidence, stop before glass. Do not
substitute shared-filesystem workers. Hidden provider internals and prior
training exposure remain outside this check.

Apply the [glass gate](../CONTRACT-ROLE-NATURAL-QWEN-02/protocol.json)
unchanged, using normal final termination as end signal. Require G1–4,
both body diagnoses with witnesses and auditor C1–3 including a rush
counterexample. Require complete documents under the same rubric below.
Publish both independently checked gate receipts and roster before T56–69.
No tuning. Keep private text out of published receipts.

## Independent assessment and replay

Two separate reviewers work blind to one another, prior judgments, model
identity and condition order. Neither produced the answers. Give each
the relevant original brief, source, first bytes and frozen public oracle.
Require line references, legal inputs, observable differences, justification
of equivalences and reasons for omissions. Reject extraneous restrictions,
patches, implementation changes, executable tests or rewritten clauses.
Score combined consequences separately from local correctness. A clause
fault needs all distinct grounded discrepancies including inherited ones.
Unsupported suspicion on a clean item counts as a false alarm. Record extra
unsupported claims separately in the rationale and invalidate scope.
A correct diagnosis of a clean body requires a source argument within its
profile. A fault needs actual and required observations. Accept equivalent
witnesses. Require one joint history in recovery, and limit Calculator
claims to source and environment assumptions.

Freeze private phase directories as follows. Use literal task names in the
roster. All hashes below are lowercase SHA-256 of exact bytes.

* captures.json is an ordered JSON array. Each object contains task,
  protocol (40-character SHA), chat (unique opaque ID), model, reasoning,
  tools (empty array), fresh (true), prompt, answer and export (hashes),
  ms (nonnegative integer), status (complete, refused, truncated, timeout,
  invalid or missing). Store task/first and task/export verbatim, zero
  answer bytes when missing. For unlaunched slots preserve an incomplete
  ledger and do not score a complete phase. Publish the ledger hash before
  review. Check distinct chats across phases.
* Store task/A.json and task/B.json with reviewer (A or B), capture
  (exact object), candidate (official candidate_sha256, null on glass
  or unusable submissions) and units. Custodian attaches metadata after
  blind coding. Each unit maps to [label, nonempty rationale]. Use exact
  roster rules with aligned, weak, strong, both, absent or unsupported.
  Use body for compliance with public requirements. Auditors also use
  C1 through the last supplied ID, joint for their conjunction against
  requirements, supplied for body compliance with that conjunction.
  These judgments take clean or fault. Scope key scope takes valid or
  invalid. Any unit may be unknown. For unavailable answers use unknown
  with reason throughout. Freeze each independent review before comparison.
  Publish the review seal, SHA-256 of concatenated ASCII file hashes in
  roster order, A then B per task, independently of the scorer.

~~~bash
python3 -B "$s/assess.py" "$private_phase" "$protocol_sha" "$phase" "$ledger_hash" "$review_seal"
~~~

Run separately with phase glass then public after the intervening gate.
[Replay](assess.py) checks custody pins, recomputes candidate receipts
from first bytes, compares labels against a separately tabulated key and
recomputes counts. It cannot authenticate exports or reason about prose.
Independent custodians must verify exports and audit both sets of reasons.
Reject any changed pin, stale subject, duplicate, omission or reordered
slot. A disagreement stays unknown and bars confirmed credit. Require
every unit correct for document acceptance. Report all disagreement
reasons and keep c2 open for unresolved adjudication or isolation gaps.

Report by role and family. Denominators are seven documents and 35 rules
per role, three faulty and four clean public bodies per role, and 21 faulty
and 13 clean supplied clauses for audit. Count unknown defects as missed
in recall, keep unknown clean separate. Precision is hits divided by hits
plus false alarms. False alarm rate divides false alarms by all clean items.
Report joint and supplied judgments separately. Charge all request bytes,
response bytes and elapsed milliseconds to each role, dividing each total
by accepted documents for cost per acceptance. Zero denominator means
undefined. Disclose unavailable token, price, CPU and review costs. Preserve
the [trace](../../../../agent-test-tasks/TRACE.md) contract-only field mapping
in the final report, with omissions explicit. This custom two-review ledger
adds disagreement and clause-level information and does not generate schema
1 events. For descriptive paired acceptance differences use author minus
auditor, resampling seven whole families with replacement 10000 times
(Python Random 604, nearest-rank 2.5 and 97.5 percentiles). Roles differ
in work, so infer no causal advantage or population ranking. Preserve
sanitized raw labels, timings, hashes, checks and reproducer separately
from private exports. Do not count public controls as model observations.
