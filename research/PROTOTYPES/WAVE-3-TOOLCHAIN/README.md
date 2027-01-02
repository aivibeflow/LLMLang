# Replaying the experimental toolchain from research wave 3

The studies in [#1106](https://github.com/aivibeflow/LLMLang/pull/1106) used
experimental builds. References to production paths, the ordinary server or
development tests in those records describe the cited checkout. Relative
links into `draft/` may point to different code or be absent on this branch.
Read those links in the [original tree](https://github.com/aivibeflow/LLMLang/tree/3f05f3362e1b29e3535fd843007566321337628e)
or the matching protocol revision. This publication leaves the current
server, MCP schema, packages, CI and ordinary tests unchanged.

## RT-33 direction for future verification budgets

The owner has limited `rows` and `history_rows` to the Boolean experiments.
The prototype used `rows` to cap the valuation domain for [one replay](../../formal-verification/RT-33/SEQUENCE-REPLAY-01/REPORT.md)
and `history_rows` to cap total reservations for [eligible history candidates](../../formal-verification/RT-33/HISTORY-ROWS-03/REPORT.md).
Neither belongs in the permanent MCP interface. Future work on
[verification orchestration](../../../PLAN.md#23-lean-logos-smt-and-solver-integration)
should apply [RT-26 accounting and limits](../../../PLAN.md#521-hierarchical-resource-accounting-and-limits-rt-26)
to **every certificate and proof checker**, including fresh checks and replay.

- Define each cost unit and measurement boundary by backend and profile,
  following [ADR-056](../../../draft/adr/056-resource-accounting-and-attribution.md).
  Boolean valuations and proof steps can measure different work. Keep
  their units distinct without adding a permanent MCP field per checker.
- [Reserve work before execution](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md)
  against the request and its parent limits. Reserve a bounded increment
  before each step if the total is unknown. Account for failed attempts
  and settle outstanding reservations even on cancellation.
- Budget admission conveys no logical validity. Only complete evidence
  checked for the exact obligation and profile can justify verification.
  Report [resource exhaustion](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
  separately from invalid evidence. Stop before unreserved work and never
  publish an incomplete proof as verified.
- End the preview budget scope on every exit from `verify_workspace`.
  Under [ADR-031](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/031-llmlang-server-mcp-package-authoring.md),
  `commit_workspace` must verify the exact revision again. Apply its own
  budget and publication checks without inheriting the preview limit.

This guidance leaves the original findings and open criteria unchanged.
It defines no new API or cost schedule.

## Inspect the final experimental tree

Use a full Git checkout at this publication commit. From the repository root,
choose a new sibling directory. The exporter uses the committed files and
a temporary Git index. It verifies the historical tree before writing files.
The output contains no Git metadata. It is suitable for inspecting source
and auditing recorded bytes. It cannot establish a revision or chronology.

```sh
python3 -B research/PROTOTYPES/WAVE-3-TOOLCHAIN/materialize.py ../wave-inspection
cd ../wave-inspection
python3 -B research/formal-verification/RT-33/HISTORY-ROWS-02/audit.py
python3 -B research/formal-verification/RT-33/HISTORY-ROWS-03/audit.py
```

[Source inventory](sources.json) records the common base, original head,
tree IDs and SHA-256 values. The 17 files under [draft](draft/) have a
`.source` suffix here and their original bytes. The [versions](versions/)
directory preserves additional intermediate experimental source, protocol,
test and study files by SHA-256 with an example source revision. Existing
main versions displaced by the research wave remain in
[the retention store](../../../tools/journal/retained/). This supplementary
inventory does not update the historical journal, assign approval, or
substitute for the original commits.

| Experimental boundary | Relevant files relative to the exported tree |
| --- | --- |
| RT-26 hosted read accounting | `draft/src/server/read_meter.rs`, `draft/build/read-executor/` |
| RT-07 Boolean row checks | `draft/src/server/boolean_certificates.rs`, `boolean_rows.rs` in the same directory |
| RT-33 negotiated query and history limits | `draft/src/server/{lib,main,boolean_requirement,sequence_proof}.rs`, `draft/build/server/boolean_replay.py` and its target |
| RT-33 state composition | `draft/build/server/Cargo.toml`, `draft/src/server/state_solver.rs` and `state_solver/composition_model.rs` under the optional `checked-state-composition` feature |
| RT-33 Alethe publication checks | `draft/build/server/tests/{alethe_unit,verification_certificate_target}.py` |

## Inspect a trial at its recorded revision

For a protocol requiring a clean checkout, retrieve the preserved history
and compare the exact commit and tree from that protocol or its evidence.
Set PIN and TREE from the same record. Do not substitute the export, the
publication commit, the final wave head or the retention checkpoint for
a different required revision. From the publication repository root run

```sh
git fetch --no-tags origin refs/heads/integration/1106-retained-candidate-e1
test "$(git rev-parse FETCH_HEAD)" = df7c09b973d52591c7b64c0b074468e1a2f5f14e &&
git merge-base --is-ancestor "${PIN:?required study revision}" FETCH_HEAD &&
test "$(git rev-parse "$PIN^{tree}")" = "${TREE:?required study tree}" &&
git worktree add --detach ../wave-trial "$PIN"
```

If a study cites a different repository or peer revision, obtain that
specific input separately. Stop if any pin or prerequisite is unavailable.
Keep the original tool versions, manifests, feature choices, budgets,
failed controls and limitations. An offline receipt audit checks saved
observations only. A new trial requires separate authorization. No new
verdict, RT-26 admission, QEMU result or peer integration follows here.


For example, the RT-07 Boolean row receipt checks the source bytes of
`boolean_certificates.rs` and `sequence_proof.rs` before later edits.
To inspect the recorded proof and negative control offline, use the
receipt commit below with the checkout procedure above. This commit
contains the audit and saved observations. The four earlier input pins
remain as recorded in the [report](../../formal-verification/RT-07/BOOLEAN-ROWS-01/REPORT.md).

```sh
PIN=60eea30dc1b895f5a614de1a6294f5049d79b189
TREE=8edb8d8f2257ca741fa653d9cad7a294f5509553
# Run the checkout procedure above with these values, then run
cd ../wave-trial
python3 -B research/formal-verification/RT-07/BOOLEAN-ROWS-01/audit.py
```
